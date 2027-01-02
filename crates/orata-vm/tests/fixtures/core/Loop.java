import android.os.Handler;
import android.os.HandlerThread;
import android.os.Looper;
import android.os.Message;
import android.os.SystemClock;

/** `Looper` dan `Handler` milik framework; `Loop.txt` ditulis tangan. */
public class Loop {
    public static void main(String[] args) throws Exception {
        Looper.prepare();
        Handler handler = new Handler(Looper.myLooper()) {
            @Override
            public void handleMessage(Message message) {
                System.out.println("pesan " + message.what);
            }
        };
        long start = SystemClock.uptimeMillis();
        handler.sendEmptyMessageDelayed(3, 40);
        handler.sendEmptyMessage(1);
        handler.post(() -> System.out.println("runnable"));
        handler.sendEmptyMessageDelayed(2, 20);

        // Pesan dari thread lain membangunkan antrean yang sedang menunggu.
        new Thread(() -> {
            SystemClock.sleep(80);
            handler.post(() -> System.out.println("dari thread lain"));
        }).start();

        HandlerThread worker = new HandlerThread("pekerja");
        worker.start();
        new Handler(worker.getLooper()).post(() -> {
            handler.sendEmptyMessageDelayed(4, 150);
            worker.quit();
        });

        handler.postDelayed(() -> {
            System.out.println("selesai " + (SystemClock.uptimeMillis() - start >= 300));
            Looper.myLooper().quit();
        }, 300);
        Looper.loop();
        worker.join();
        System.out.println(worker.isAlive());
    }
}
