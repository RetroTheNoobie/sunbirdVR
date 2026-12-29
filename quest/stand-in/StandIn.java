package com.discord.phoenix_launch;

import android.app.Activity;
import android.os.Bundle;
import android.widget.TextView;

public final class StandIn extends Activity {
   static {
      // Pulls in the loader through libapp.so's patched dependency, as Discord does.
      System.loadLibrary("app");
   }

   @Override
   protected void onCreate(Bundle state) {
      super.onCreate(state);
      TextView text = new TextView(this);
      text.setText("Phoenix: " + PhoenixLaunch.enabled(this));
      setContentView(text);
   }
}
