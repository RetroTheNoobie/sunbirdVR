//! APK Signature Schemes v2 and v3 with phoenix's key. v3 carries the proof of
//! rotation from the key earlier builds used (see `keys/README.md`), so either
//! kind of install updates in place on Android 9+. Android 7 and 8 only read
//! v2, which has no rotation, so there a patched build installs fresh.

use std::{
   borrow::Cow,
   mem,
   num::NonZero,
   ops::Range,
   panic,
   slice,
   sync::atomic::{
      AtomicUsize,
      Ordering,
   },
   thread,
};

use memchr::memmem;
use rsa::{
   Pkcs1v15Sign,
   PrivateKey,
   PublicKey,
   pkcs8::{
      DecodePrivateKey,
      DecodePublicKey,
      EncodePublicKey,
   },
   traits::PublicKeyParts,
};
use sha2::{
   Digest,
   Sha256,
   Sha512,
};

use crate::{
   Error,
   bytes::{
      Bytes,
      le32,
   },
   zip::{
      Archive,
      Source,
      directory,
   },
};

const KEY: &[u8] = include_bytes!("../keys/phoenix.pk8");
const CERTIFICATE: &[u8] = include_bytes!("../keys/phoenix.der");
/// apksigner's lineage file, a 12-byte header in front of the proof-of-rotation
/// attribute value.
const LINEAGE: &[u8] = include_bytes!("../keys/lineage");

const V2_BLOCK: u32 = 0x7109_871A;
const V3_BLOCK: u32 = 0xF053_68C0;
/// v2's stripping protection, so Android 9+ rejects the APK if the v3 block is
/// removed.
const STRIPPING_PROTECTION: u32 = 0xBEEF_F00D;
const V3_SCHEME: u32 = 3;
const PROOF_OF_ROTATION: u32 = 0x3BA0_6F8C;
const ROTATION_MIN_SDK: u32 = 28;
const MAX_SDK: u32 = 0x7FFF_FFFF;
const CHUNK: usize = 1 << 20;
const MAGIC: &[u8] = b"APK Sig Block 42";

/// apksigner's choice, SHA-512 for RSA keys over 3072 bits.
#[derive(Clone, Copy)]
enum Hash {
   Sha256,
   Sha512,
}

impl Hash {
   const fn algorithm(self) -> u32 {
      match self {
         Self::Sha256 => 0x0103,
         Self::Sha512 => 0x0104,
      }
   }

   fn digest(self, parts: &[&[u8]]) -> Vec<u8> {
      fn run<D: Digest>(parts: &[&[u8]]) -> Vec<u8> {
         let mut hasher = D::new();
         for part in parts {
            hasher.update(part);
         }
         hasher.finalize().to_vec()
      }
      match self {
         Self::Sha256 => run::<Sha256>(parts),
         Self::Sha512 => run::<Sha512>(parts),
      }
   }

   /// The digest over every chunk's digest.
   fn top(self, digests: &[Vec<u8>]) -> Result<Vec<u8>, Error> {
      let count = le32(digests.len())?;
      let mut top = vec![&[0x5A][..], &count];
      top.extend(digests.iter().map(Vec::as_slice));
      Ok(self.digest(&top))
   }

   fn padding(self) -> Pkcs1v15Sign {
      match self {
         Self::Sha256 => Pkcs1v15Sign::new::<Sha256>(),
         Self::Sha512 => Pkcs1v15Sign::new::<Sha512>(),
      }
   }

   /// This algorithm's value in a signing block's list of digests or
   /// signatures.
   fn find(self, mut list: &[u8]) -> Result<Option<&[u8]>, Error> {
      while !list.is_empty() {
         let mut item = take(&mut list)?;
         let algorithm = u32::from_le_bytes(Bytes(item).array(0)?);
         item = &item[4..];
         if algorithm == self.algorithm() {
            return take(&mut item).map(Some);
         }
      }
      Ok(None)
   }

   /// The digest of one chunk, given as the slices of the parts it spans.
   fn chunk(self, slices: &[&[u8]]) -> Result<Vec<u8>, Error> {
      let size = le32(slices.iter().map(|slice| slice.len()).sum())?;
      let parts = [&[0xA5][..], &size]
         .into_iter()
         .chain(slices.iter().copied());
      Ok(self.digest(&parts.collect::<Vec<_>>()))
   }
}

struct SigningKey {
   key:     PrivateKey,
   public:  Vec<u8>,
   hash:    Hash,
   lineage: &'static [u8],
}

impl SigningKey {
   fn load() -> Result<Self, Error> {
      let key = PrivateKey::from_pkcs8_der(KEY).map_err(|source| Error::Key(source.to_string()))?;
      let public = key
         .to_public_key()
         .to_public_key_der()
         .map_err(|source| Error::Key(source.to_string()))?
         .into_vec();
      let hash = if key.size() * 8 > 3072 {
         Hash::Sha512
      } else {
         Hash::Sha256
      };
      let lineage = LINEAGE
         .get(12..)
         .ok_or_else(|| Error::Key("lineage file truncated".into()))?;
      Ok(Self {
         key,
         public,
         hash,
         lineage,
      })
   }

   fn block(&self, digests: &[Vec<u8>]) -> Result<Vec<u8>, Error> {
      let digest = self.hash.top(digests)?;

      let algorithm = self.hash.algorithm().to_le_bytes();
      let digests = prefixed(&prefixed(&[&algorithm[..], &prefixed(&digest)?].concat())?)?;
      let certificates = prefixed(&prefixed(CERTIFICATE)?)?;
      let public = prefixed(&self.public)?;
      let sign_data = |data: &[u8]| -> Result<Vec<u8>, Error> {
         let signature = self
            .key
            .sign(self.hash.padding(), &self.hash.digest(&[data]))
            .map_err(|source| Error::Key(source.to_string()))?;
         prefixed(&prefixed(
            &[&algorithm[..], &prefixed(&signature)?].concat(),
         )?)
      };

      let v2_attributes = prefixed(&prefixed(
         &[STRIPPING_PROTECTION.to_le_bytes(), V3_SCHEME.to_le_bytes()].concat(),
      )?)?;
      let v2_data = [&digests[..], &certificates, &v2_attributes].concat();
      let v2_signers = prefixed(&prefixed(
         &[&prefixed(&v2_data)?[..], &sign_data(&v2_data)?, &public].concat(),
      )?)?;

      let sdk = [ROTATION_MIN_SDK.to_le_bytes(), MAX_SDK.to_le_bytes()].concat();
      let v3_attributes = prefixed(&prefixed(
         &[&PROOF_OF_ROTATION.to_le_bytes()[..], self.lineage].concat(),
      )?)?;
      let v3_data = [&digests[..], &certificates, &sdk, &v3_attributes].concat();
      let v3_signers = prefixed(&prefixed(
         &[
            &prefixed(&v3_data)?[..],
            &sdk,
            &sign_data(&v3_data)?,
            &public,
         ]
         .concat(),
      )?)?;

      let pair = |id: u32, signers: &[u8]| {
         [
            &((4 + signers.len()) as u64).to_le_bytes()[..],
            &id.to_le_bytes(),
            signers,
         ]
         .concat()
      };
      let pairs = [pair(V2_BLOCK, &v2_signers), pair(V3_BLOCK, &v3_signers)].concat();
      let size = ((pairs.len() + 8 + MAGIC.len()) as u64).to_le_bytes();
      Ok([&size[..], &pairs, &size, MAGIC].concat())
   }
}

/// Incremental APK v2/v3 signer: hashes entries in 1 MiB chunks as they stream
/// out, keeping at most one chunk buffered instead of the whole archive.
pub struct Signer {
   signing: SigningKey,
   digests: Vec<Vec<u8>>,
   buf:     Vec<u8>,
}

impl Signer {
   pub fn new() -> Result<Self, Error> {
      Ok(Self {
         signing: SigningKey::load()?,
         digests: Vec::new(),
         buf:     Vec::new(),
      })
   }

   pub fn update(&mut self, mut bytes: &[u8]) -> Result<(), Error> {
      if !self.buf.is_empty() {
         let take = bytes.len().min(CHUNK - self.buf.len());
         self.buf.extend_from_slice(&bytes[..take]);
         bytes = &bytes[take..];
         if self.buf.len() == CHUNK {
            self.digests.push(self.signing.hash.chunk(&[&self.buf])?);
            self.buf.clear();
         }
      }
      while bytes.len() >= CHUNK {
         let (head, tail) = bytes.split_at(CHUNK);
         self.digests.push(self.signing.hash.chunk(&[head])?);
         bytes = tail;
      }
      if !bytes.is_empty() {
         self.buf.extend_from_slice(bytes);
      }
      Ok(())
   }

   pub fn update_source<S: Source + ?Sized>(
      &mut self,
      source: &S,
      range: Range<usize>,
   ) -> Result<(), Error> {
      let mut at = range.start;
      while at < range.end {
         let end = at.saturating_add(CHUNK).min(range.end);
         let piece = source.read(at..end)?;
         self.update(&piece)?;
         at = end;
      }
      Ok(())
   }

   fn finish_section(&mut self) -> Result<(), Error> {
      if !self.buf.is_empty() {
         self.digests.push(self.signing.hash.chunk(&[&self.buf])?);
         self.buf.clear();
      }
      Ok(())
   }

   /// Finishes hashing the entries, central directory and pre-block end record,
   /// updates `end`'s central directory offset past the signing block, and
   /// returns the signing block.
   pub fn finish(
      mut self,
      entries_len: usize,
      central: &[u8],
      end: &mut [u8],
   ) -> Result<Vec<u8>, Error> {
      self.finish_section()?;
      self.update(central)?;
      self.finish_section()?;
      self.update(end)?;
      self.finish_section()?;
      let block = self.signing.block(&self.digests)?;
      let start = le32(entries_len + block.len())?;
      end.get_mut(16..20)
         .ok_or(Error::Truncated)?
         .copy_from_slice(&start);
      Ok(block)
   }
}

/// The signing block in front of `apk`'s central directory, and where it is.
fn signing_block(apk: &[u8]) -> Result<Option<Range<usize>>, Error> {
   let start = directory(apk)?.range.start;
   let bytes = Bytes(apk);
   let magic = start.checked_sub(MAGIC.len()).ok_or(Error::Truncated)?;
   if bytes.slice(magic..start)? != MAGIC {
      return Ok(None);
   }
   let size = magic.checked_sub(8).ok_or(Error::Truncated)?;
   let block = usize::try_from(u64::from_le_bytes(bytes.array(size)?))
      .ok()
      .and_then(|length| start.checked_sub(length.checked_add(8)?))
      .ok_or(Error::Truncated)?;
   Ok(Some(block..start))
}

/// Whether `apk`'s signing block carries phoenix's certificate, as every APK
/// this crate signs does and an APK signed with another key does not.
pub fn by_phoenix(apk: &[u8]) -> Result<bool, Error> {
   let Some(block) = signing_block(apk)? else {
      return Ok(false);
   };
   Ok(memmem::find(Bytes(apk).slice(block)?, CERTIFICATE).is_some())
}

/// Whether v2 proves every byte of `apk` was signed by the key of the
/// certificate with this SHA-256. False also for an algorithm other than
/// RSA PKCS#1 v1.5, which is all that Discord and phoenix use.
pub fn by(apk: &[u8], certificate: &[u8; 32]) -> Result<bool, Error> {
   let Some(block) = signing_block(apk)? else {
      return Ok(false);
   };
   let mut pairs = Bytes(apk).slice(block.start + 8..block.end - MAGIC.len() - 8)?;
   let mut signers = None;
   while !pairs.is_empty() {
      let length = usize::try_from(u64::from_le_bytes(Bytes(pairs).array(0)?))
         .map_err(|_| Error::Truncated)?;
      let end = length.checked_add(8).ok_or(Error::Truncated)?;
      let pair = Bytes(pairs).slice(8..end)?;
      if u32::from_le_bytes(Bytes(pair).array(0)?) == V2_BLOCK {
         signers = Some(&pair[4..]);
      }
      pairs = &pairs[end..];
   }
   let Some(mut signers) = signers else {
      return Ok(false);
   };
   let mut signer = take(&mut take(&mut signers)?)?;
   let data = take(&mut signer)?;
   let signatures = take(&mut signer)?;
   let public = take(&mut signer)?;
   let mut fields = data;
   let digests = take(&mut fields)?;
   let signed_with = take(&mut take(&mut fields)?)?;
   // A certificate holds its public key as the same bytes the block repeats.
   if Sha256::digest(signed_with)[..] != certificate[..]
      || memmem::find(signed_with, public).is_none()
   {
      return Ok(false);
   }
   let public =
      PublicKey::from_public_key_der(public).map_err(|source| Error::Key(source.to_string()))?;

   for hash in [Hash::Sha256, Hash::Sha512] {
      let (Some(signature), Some(digest)) = (hash.find(signatures)?, hash.find(digests)?) else {
         continue;
      };
      let central = directory(apk)?.range;
      let mut end = apk[central.end..].to_vec();
      end.get_mut(16..20)
         .ok_or(Error::Truncated)?
         .copy_from_slice(&le32(block.start)?);
      let mut chunks = Vec::new();
      let sections = [&apk[..block.start], &apk[central], &end].map(Cow::Borrowed);
      for section in &sections {
         split_section(slice::from_ref(section), &mut chunks);
      }
      return Ok(public
         .verify(hash.padding(), &hash.digest(&[data]), signature)
         .is_ok()
         && hash.top(&digest_chunks(hash, &chunks)?)? == digest);
   }
   Ok(false)
}

/// The next field of a signing block, a u32 length and as many bytes.
fn take<'b>(from: &mut &'b [u8]) -> Result<&'b [u8], Error> {
   let length = u32::from_le_bytes(Bytes(from).array(0)?) as usize;
   let end = length.checked_add(4).ok_or(Error::Truncated)?;
   let field = from.get(4..end).ok_or(Error::Truncated)?;
   *from = &from[end..];
   Ok(field)
}

/// Signs `archive`: the signing block goes in front of the central directory
/// and the end record points past it.
pub fn sign(archive: &mut Archive<'_>) -> Result<(), Error> {
   let signing = SigningKey::load()?;

   let directory = archive.directory;
   let (entries, rest) = archive.parts.split_at(directory);
   let mut chunks = Vec::new();
   for section in [entries, &rest[..1], &rest[1..]] {
      split_section(section, &mut chunks);
   }
   let digests = digest_chunks(signing.hash, &chunks)?;
   let block = signing.block(&digests)?;

   let start = le32(entries.iter().map(|part| part.len()).sum::<usize>() + block.len())?;
   let end = archive.parts[directory + 1].to_mut();
   end[16..20].copy_from_slice(&start);
   archive.parts.insert(directory, Cow::Owned(block));
   Ok(())
}

/// Splits one section into 1 MiB chunks, each the slices of the parts it
/// spans. A chunk may span parts but never another section.
fn split_section<'p>(parts: &'p [Cow<'_, [u8]>], out: &mut Vec<Vec<&'p [u8]>>) {
   let mut chunk = Vec::new();
   let mut filled = 0;
   for part in parts {
      let mut rest = &part[..];
      while !rest.is_empty() {
         let (head, tail) = rest.split_at(rest.len().min(CHUNK - filled));
         chunk.push(head);
         filled += head.len();
         rest = tail;
         if filled == CHUNK {
            out.push(mem::take(&mut chunk));
            filled = 0;
         }
      }
   }
   if !chunk.is_empty() {
      out.push(chunk);
   }
}

/// The digests of `chunks` in order. Chunks are hashed independently, so on
/// native targets threads take them one at a time from a shared index.
fn digest_chunks(hash: Hash, chunks: &[Vec<&[u8]>]) -> Result<Vec<Vec<u8>>, Error> {
   let threads = if cfg!(target_arch = "wasm32") {
      1
   } else {
      thread::available_parallelism().map_or(1, NonZero::get)
   };
   let next = AtomicUsize::new(0);
   let work = || {
      let mut done = Vec::new();
      loop {
         let index = next.fetch_add(1, Ordering::Relaxed);
         let Some(chunk) = chunks.get(index) else {
            return Ok::<_, Error>(done);
         };
         done.push((index, hash.chunk(chunk)?));
      }
   };
   let mut done = thread::scope(|scope| {
      // A thread the OS refuses leaves its share to the others, this one
      // included.
      let workers = (1..threads.min(chunks.len()))
         .filter_map(|_| thread::Builder::new().spawn_scoped(scope, work).ok())
         .collect::<Vec<_>>();
      let mut done = work()?;
      for worker in workers {
         done.extend(
            worker
               .join()
               .unwrap_or_else(|panic| panic::resume_unwind(panic))?,
         );
      }
      Ok::<_, Error>(done)
   })?;
   done.sort_unstable_by_key(|&(index, _)| index);
   Ok(done.into_iter().map(|(_, digest)| digest).collect())
}

/// `bytes` behind its u32 length.
fn prefixed(bytes: &[u8]) -> Result<Vec<u8>, Error> {
   Ok([&le32(bytes.len())?[..], bytes].concat())
}

#[cfg(test)]
mod tests {
   use super::*;
   use crate::zip::{
      self,
      Entry,
      Writer,
   };

   #[test]
   fn proves_who_signed_every_byte() {
      let entry = Entry::stored("a".to_owned(), vec![7; CHUNK + 9]).unwrap();
      let mut archive = zip::write(vec![entry]).unwrap();
      sign(&mut archive).unwrap();
      let mut apk = archive.parts.concat();
      let ours = Sha256::digest(CERTIFICATE).into();
      assert!(by(&apk, &ours).unwrap());
      assert!(!by(&apk, &[0; 32]).unwrap());
      apk[CHUNK] ^= 1;
      assert!(!by(&apk, &ours).unwrap());
   }

   #[test]
   fn streaming_signer_matches_batch_sign() {
      let sizes = [0usize, 13, CHUNK - 1, CHUNK, CHUNK + 7, 2 * CHUNK + 500];
      let payloads = sizes
         .into_iter()
         .enumerate()
         .map(|(i, len)| {
            (format!("entry_{i}"), vec![
               u8::try_from(i)
                  .unwrap()
                  .wrapping_mul(37);
               len
            ])
         })
         .collect::<Vec<_>>();

      let entries = payloads
         .iter()
         .map(|(name, data)| Entry::stored(name.clone(), &data[..]).unwrap())
         .collect::<Vec<_>>();
      let mut archive = zip::write(entries).unwrap();
      sign(&mut archive).unwrap();
      let batch = archive
         .parts
         .into_iter()
         .flat_map(Cow::into_owned)
         .collect::<Vec<_>>();

      let mut writer = Writer::default();
      let mut signer = Signer::new().unwrap();
      let mut streamed = Vec::new();
      for (name, data) in &payloads {
         let entry = Entry::stored(name.clone(), &data[..]).unwrap();
         let local = writer
            .local(
               &entry.name,
               entry.method,
               entry.crc,
               entry.size,
               entry.raw.len(),
            )
            .unwrap();
         signer.update(&local).unwrap();
         streamed.extend_from_slice(&local);
         signer.update_source(&data[..], 0..data.len()).unwrap();
         streamed.extend_from_slice(data);
      }
      let entries_len = streamed.len();
      let [central, mut end] = writer.finish().unwrap();
      let block = signer.finish(entries_len, &central, &mut end).unwrap();
      streamed.extend_from_slice(&block);
      streamed.extend_from_slice(&central);
      streamed.extend_from_slice(&end);

      assert_eq!(streamed, batch);
   }
}
