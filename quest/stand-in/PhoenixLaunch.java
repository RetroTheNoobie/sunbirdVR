package com.discord.phoenix_launch;

import android.content.Context;

/** Named and shaped like the class in Discord that decides whether to start Phoenix. */
public final class PhoenixLaunch {
   public static boolean enabled(Context context) {
      return "phoenix".equals(context.getSharedPreferences("launch", 0).getString("client", ""));
   }
}
