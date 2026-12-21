package io.github.helionacon.jerasim;

import android.app.NativeActivity;
import android.content.Intent;

/**
 * JeraSim's activity. It is a plain NativeActivity (the Rust code in libjerasim.so does
 * everything) with one addition: when the app is already running and the system hands it a file
 * through «Abrir con» or «Compartir», onNewIntent stores that intent with setIntent, so the
 * native side can see it with getIntent() and open the file. Without this, singleTask would keep
 * the old launch intent and the file would be ignored.
 */
public class MainActivity extends NativeActivity {
    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        setIntent(intent);
    }
}
