public class RuntimeErrors {
    static int depth;

    static void recurse() {
        depth++;
        recurse();
    }

    static void attempt(Runnable action) {
        try {
            action.run();
            System.out.println("tidak melempar");
        } catch (ArithmeticException e) {
            System.out.println("ArithmeticException");
        } catch (ArrayIndexOutOfBoundsException e) {
            System.out.println("AIOOBE " + e.getMessage());
        } catch (StringIndexOutOfBoundsException e) {
            System.out.println("SIOOBE");
        } catch (NegativeArraySizeException e) {
            System.out.println("NegativeArraySize " + e.getMessage());
        } catch (NullPointerException e) {
            System.out.println("NPE");
        } catch (StackOverflowError e) {
            System.out.println("StackOverflowError");
        }
    }

    public static void main(String[] args) {
        int[] values = new int[3];
        String nothing = null;
        attempt(() -> values[0] = 1 / values[1]);
        attempt(() -> values[3] = 1);
        attempt(() -> "abc".charAt(9));
        attempt(() -> new Object[-2].hashCode());
        attempt(() -> nothing.length());
        attempt(() -> recurse());
        System.out.println(depth > 100);
        try {
            long[] huge = new long[Integer.MAX_VALUE];
            huge[depth] = depth;
            System.out.println(huge[0]);
        } catch (OutOfMemoryError e) {
            System.out.println("OutOfMemoryError");
        }
    }
}
