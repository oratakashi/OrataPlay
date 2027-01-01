public class Custom {
    static class AppException extends Exception {
        AppException(String message, Throwable cause) {
            super(message, cause);
        }
    }

    static class NotFound extends AppException {
        NotFound(String what) {
            super("tidak ada: " + what, null);
        }
    }

    static void load(int mode) throws AppException {
        try {
            if (mode == 0) {
                throw new NotFound("berkas");
            }
            if (mode == 1) {
                Object nothing = null;
                nothing.hashCode();
            }
            int[] values = new int[1];
            values[mode] = 1;
        } catch (NullPointerException | ArrayIndexOutOfBoundsException e) {
            throw new AppException("gagal memuat " + mode, e);
        }
    }

    public static void main(String[] args) {
        for (int mode = 0; mode < 3; mode++) {
            try {
                load(mode);
            } catch (NotFound e) {
                System.out.println(e.getMessage() + " " + (e.getCause() == null));
            } catch (AppException e) {
                System.out.println(e.getMessage() + " karena " + e.getCause().getClass().getSimpleName());
            }
        }
        System.out.println(new IllegalStateException("x"));
        System.out.println(new RuntimeException());
        System.out.println(new RuntimeException(new Error("akar")).getMessage());
    }
}
