public class Suppressed {
    static class Resource implements AutoCloseable {
        private final String name;
        private final boolean fail;

        Resource(String name, boolean fail) {
            this.name = name;
            this.fail = fail;
            System.out.println("buka " + name);
        }

        @Override
        public void close() {
            System.out.println("tutup " + name);
            if (fail) {
                throw new IllegalStateException("gagal tutup " + name);
            }
        }
    }

    static void use(boolean bodyFails) {
        try (Resource a = new Resource("a", true); Resource b = new Resource("b", true)) {
            if (bodyFails) {
                throw new RuntimeException("isi gagal");
            }
        } catch (RuntimeException e) {
            System.out.println(e.getMessage());
            for (Throwable other : e.getSuppressed()) {
                System.out.println("  ditekan: " + other.getMessage());
            }
        }
    }

    public static void main(String[] args) {
        use(true);
        use(false);
        try (Resource c = new Resource("c", false)) {
            System.out.println("isi " + c.name);
        }
    }
}
