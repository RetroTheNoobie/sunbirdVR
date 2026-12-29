// What the patcher looks for in Discord's libapp.so: an evaluator that returns
// 2 (None) early, then reads the access experiment's name, and a liblog.so
// dependency for the loader to take the place of.
#include <android/log.h>

__attribute__((visibility("hidden"))) const struct {
   const char *name;
   unsigned long len;
} experiment = {"2026-11-phoenix-app-access", 26};

int evaluate(const void *gate);
__asm__(".text\n"
        ".globl evaluate\n"
        ".hidden evaluate\n"
        ".type evaluate, %function\n"
        "evaluate:\n"
        ".cfi_startproc\n"
        "  cbnz x0, 1f\n"
        "  mov w0, #2\n"
        "  ret\n"
        "1:\n"
        "  adrp x8, experiment\n"
        "  ldr x9, [x8, :lo12:experiment]\n"
        "  ldrb w0, [x9]\n"
        "  cmp w0, #0\n"
        "  cset w0, eq\n"
        "  ret\n"
        ".cfi_endproc\n"
        ".size evaluate, .-evaluate\n");

int allowed(const void *gate) {
   __android_log_print(ANDROID_LOG_INFO, "stand-in", "asked");
   return evaluate(gate) == 1;
}
