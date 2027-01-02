// Stub kompilasi untuk API tersembunyi; tidak ikut masuk core.dex, yang dipakai kelas image.
package android.view;

public abstract class InputEventSender {
    public InputEventSender(InputChannel channel, android.os.Looper looper) {}
    public void onInputEventFinished(int seq, boolean handled) {}
    public final boolean sendInputEvent(int seq, InputEvent event) { return false; }
    public void dispose() {}
}
