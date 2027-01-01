public class Counter {
    private int count;

    synchronized void add() {
        count++;
    }

    static int shared;

    public static void main(String[] args) throws InterruptedException {
        Counter counter = new Counter();
        Object lock = new Object();
        Runnable work = () -> {
            for (int i = 0; i < 20000; i++) {
                counter.add();
                synchronized (lock) {
                    shared += 2;
                }
            }
        };
        Thread a = new Thread(work);
        Thread b = new Thread(work);
        a.start();
        b.start();
        a.join();
        b.join();
        System.out.println(counter.count + " " + shared + " " + a.isAlive());
    }
}
