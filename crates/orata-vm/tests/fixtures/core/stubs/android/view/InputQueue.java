// Stub kompilasi untuk API tersembunyi; tidak ikut masuk core.dex, yang dipakai kelas image.
package android.view;

public final class InputQueue {
    public interface FinishedInputEventCallback {
        void onFinishedInputEvent(Object token, boolean handled);
    }
    public InputQueue() {}
    public void sendInputEvent(InputEvent event, Object token, boolean predispatch,
            FinishedInputEventCallback callback) {}
    public void dispose() {}
}
