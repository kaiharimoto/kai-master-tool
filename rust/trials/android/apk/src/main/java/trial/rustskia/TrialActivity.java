package trial.rustskia;

import android.os.Bundle;
import androidx.core.view.WindowCompat;
import com.google.androidgamesdk.GameActivity;

/**
 * The trial's one activity: GameActivity under the trial's own name. GameActivity loads the library the manifest names
 * ({@code android.app.lib_name}) and runs its {@code android_main} on a thread of its own.
 *
 * <p>The one thing added: the window is laid out edge to edge, under the system bars, so a point on the screen is the
 * same point in the window and the walk can check that a tap lands where it was made. The scene keeps its top clear of
 * the status bar itself.
 */
public final class TrialActivity extends GameActivity {
    @Override
    protected void onCreate(Bundle savedInstanceState) {
        WindowCompat.setDecorFitsSystemWindows(getWindow(), false);
        super.onCreate(savedInstanceState);
    }
}
