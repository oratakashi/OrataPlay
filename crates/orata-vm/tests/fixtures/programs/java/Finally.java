public class Finally {
    @SuppressWarnings("finally")
    static int override() {
        try {
            throw new IllegalStateException("hilang");
        } finally {
            return 2;
        }
    }

    static int keep() {
        int value = 1;
        try {
            return value;
        } finally {
            value = 99;
        }
    }

    static void nested() {
        try {
            try {
                try {
                    System.out.println("inti");
                    throw new IllegalArgumentException("dalam");
                } finally {
                    System.out.println("finally 1");
                }
            } catch (IllegalStateException e) {
                System.out.println("salah tangkap");
            } finally {
                System.out.println("finally 2");
            }
        } catch (RuntimeException e) {
            System.out.println("tangkap " + e.getMessage());
        } finally {
            System.out.println("finally 3");
        }
    }

    public static void main(String[] args) {
        System.out.println(override());
        System.out.println(keep());
        nested();
        for (int i = 0; i < 3; i++) {
            try {
                if (i == 1) {
                    continue;
                }
                System.out.println("putaran " + i);
            } finally {
                System.out.println("selesai " + i);
            }
        }
    }
}
