public class ExitCode {
    static void stop(int status) {
        try {
            System.out.println("sebelum");
            System.exit(status);
        } finally {
            System.out.println("finally tidak boleh jalan");
        }
    }

    public static void main(String[] args) throws InterruptedException {
        System.out.print("a");
        System.out.println('b');
        // `exit` dari thread lain juga menghentikan `main` yang sedang menunggu.
        Thread worker = new Thread(() -> stop(3));
        worker.start();
        worker.join();
        System.out.println("sesudah");
    }
}
