// Stub kompilasi untuk API tersembunyi; tidak ikut masuk core.dex, yang dipakai kelas image.
package android.view;

public abstract class InputEventReceiver {
    public InputEventReceiver(InputChannel channel, android.os.Looper looper) {}
    public void onInputEvent(InputEvent event) {}
    public final void finishInputEvent(InputEvent event, boolean handled) {}
    public android.os.IBinder getToken() { return null; }
    public boolean probablyHasInput() { return false; }
    public final boolean consumeBatchedInputEvents(long frameTimeNanos) { return false; }
    public void dispose() {}
}
