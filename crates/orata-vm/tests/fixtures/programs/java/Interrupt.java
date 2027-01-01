public class Interrupt {
    public static void main(String[] args) throws InterruptedException {
        Thread sleeper = new Thread(() -> {
            try {
                Thread.sleep(60000);
                System.out.println("bangun sendiri");
            } catch (InterruptedException e) {
                System.out.println("diinterupsi, status " + Thread.currentThread().isInterrupted());
            }
        });
        sleeper.start();
        sleeper.interrupt();
        sleeper.join();
        Object monitor = new Object();
        Thread.currentThread().interrupt();
        synchronized (monitor) {
            try {
                monitor.wait();
            } catch (InterruptedException e) {
                System.out.println("wait diinterupsi");
            }
        }
        System.out.println(Thread.interrupted() + " " + sleeper.isAlive());
        Thread daemon = new Thread(() -> {
            while (true) {
                Thread.yield();
            }
        });
        daemon.setDaemon(true);
        daemon.start();
        System.out.println("selesai");
    }
}
