import android.os.Looper;
import android.os.Parcel;
import android.view.InputChannel;
import android.view.InputEvent;
import android.view.InputEventReceiver;
import android.view.InputEventSender;
import android.view.InputQueue;
import android.view.KeyEvent;
import android.view.MotionEvent;

/** Pipa event: sepasang {@code InputChannel} di dalam satu proses. `Pipa.txt` ditulis tangan. */
public class Pipa {
    private static int finished;

    public static void main(String[] args) {
        Looper.prepare();
        Looper looper = Looper.myLooper();

        InputChannel[] pair = InputChannel.openInputChannelPair("uji");
        System.out.println(pair[0].getName() + ", " + pair[1].getName());
        System.out.println(pair[0].getToken() == pair[1].getToken());

        // Channel yang lewat parcel dan `dup` menunjuk ujung yang sama.
        Parcel parcel = Parcel.obtain();
        pair[1].writeToParcel(parcel, 1);
        parcel.setDataPosition(0);
        InputChannel client = new InputChannel();
        client.readFromParcel(parcel);
        parcel.recycle();
        InputChannel server = pair[0].dup();
        pair[0].dispose();
        System.out.println(server.getName() + ", " + client.getName());

        InputEventSender sender = new InputEventSender(server, looper) {
            @Override
            public void onInputEventFinished(int seq, boolean handled) {
                System.out.println("selesai " + seq + " " + handled);
                if (++finished == 2) {
                    looper.quit();
                }
            }
        };
        // Dikirim sebelum ada receiver: menunggu di channel. Aslinya boleh diubah sesudahnya.
        KeyEvent key = new KeyEvent(KeyEvent.ACTION_DOWN, KeyEvent.KEYCODE_A);
        System.out.println(sender.sendInputEvent(7, key));
        MotionEvent motion = MotionEvent.obtain(100, 100, MotionEvent.ACTION_DOWN, 3, 4, 0);
        System.out.println(sender.sendInputEvent(8, motion));
        System.out.println(sender.sendInputEvent(0, motion));
        motion.setAction(MotionEvent.ACTION_UP);
        motion.recycle();

        InputEventReceiver receiver = new InputEventReceiver(client, looper) {
            @Override
            public void onInputEvent(InputEvent event) {
                boolean isKey = event instanceof KeyEvent;
                if (isKey) {
                    KeyEvent got = (KeyEvent) event;
                    System.out.println("tombol " + got.getAction() + " " + got.getKeyCode()
                            + " salinan " + (got != key));
                } else {
                    MotionEvent got = (MotionEvent) event;
                    System.out.println("gerak " + got.getAction() + " " + got.getX() + " "
                            + got.getY());
                }
                finishInputEvent(event, isKey);
            }
        };
        System.out.println(receiver.getToken() == server.getToken());
        System.out.println(receiver.probablyHasInput() + " "
                + receiver.consumeBatchedInputEvents(-1));
        Looper.loop();

        receiver.dispose();
        client.dispose();
        System.out.println(sender.sendInputEvent(9, key));
        sender.dispose();
        server.dispose();

        // Tanpa `NativeActivity` tidak ada yang memakan isi `InputQueue`: langsung selesai.
        new Thread(() -> {
            Looper.prepare();
            InputQueue queue = new InputQueue();
            queue.sendInputEvent(key, "antrean", false, (token, handled) -> {
                System.out.println(token + " " + handled);
                queue.dispose();
                Looper.myLooper().quit();
            });
            Looper.loop();
        }).start();
    }
}
