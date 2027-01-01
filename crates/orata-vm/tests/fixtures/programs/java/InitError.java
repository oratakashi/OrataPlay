public class InitError {
    static class Broken {
        static int value;

        static {
            System.out.println("mulai static");
            if (value == 0) {
                throw new IllegalStateException("rusak");
            }
        }

        static void touch() {}
    }

    public static void main(String[] args) {
        for (int i = 0; i < 2; i++) {
            try {
                Broken.touch();
            } catch (ExceptionInInitializerError e) {
                System.out.println("EIIE " + e.getCause().getMessage());
            } catch (NoClassDefFoundError e) {
                System.out.println("NoClassDefFoundError");
            }
        }
    }
}
