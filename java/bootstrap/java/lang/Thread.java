package java.lang;

/** Status thread disimpan VM; objek ini hanya memegang nomornya. */
public class Thread implements Runnable {
    private Runnable target;
    private boolean daemon;
    /** 0 berarti belum pernah dijalankan. */
    private int vmId;

    public Thread() {}

    public Thread(Runnable target) {
        this.target = target;
    }

    public void run() {
        if (target != null) {
            target.run();
        }
    }

    public native void start();

    public final void join() throws InterruptedException {
        join(0L);
    }

    public final native void join(long millis) throws InterruptedException;

    public final native boolean isAlive();

    public final void setDaemon(boolean on) {
        if (vmId != 0) {
            throw new IllegalThreadStateException();
        }
        daemon = on;
    }

    public final boolean isDaemon() {
        return daemon;
    }

    public native void interrupt();

    public native boolean isInterrupted();

    public static native boolean interrupted();

    public static native Thread currentThread();

    public static native void sleep(long millis) throws InterruptedException;

    public static native void yield();
}
