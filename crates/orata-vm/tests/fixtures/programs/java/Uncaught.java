public class Uncaught {
    public static void main(String[] args) {
        System.out.println("sebelum");
        try {
            System.out.println("di dalam try");
        } finally {
            System.out.println("finally jalan");
        }
        throw new IllegalStateException("tidak ditangkap");
    }
}
