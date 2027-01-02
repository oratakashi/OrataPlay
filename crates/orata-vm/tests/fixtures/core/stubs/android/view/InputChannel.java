// Stub kompilasi untuk API tersembunyi; tidak ikut masuk core.dex, yang dipakai kelas image.
package android.view;

public final class InputChannel {
    public static InputChannel[] openInputChannelPair(String name) { return null; }
    public InputChannel dup() { return null; }
    public void dispose() {}
    public String getName() { return null; }
    public android.os.IBinder getToken() { return null; }
    public void writeToParcel(android.os.Parcel out, int flags) {}
    public void readFromParcel(android.os.Parcel in) {}
}
