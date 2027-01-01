public class Division {
    static void show(int a, int b) {
        System.out.println(a + " / " + b + " = " + (a / b) + " rem " + (a % b));
    }

    public static void main(String[] args) {
        show(7, 2);
        show(-7, 2);
        show(7, -2);
        show(Integer.MIN_VALUE, -1);
        long big = Long.MIN_VALUE;
        System.out.println((big / -1) + " " + (big % -1));
        try {
            show(1, 0);
        } catch (ArithmeticException e) {
            // Pesannya berbeda antara ART ("divide by zero") dan JVM.
            System.out.println(e.getClass().getName());
        }
        double zero = 0.0;
        System.out.println(1 / zero);
        System.out.println(-1 / zero);
        System.out.println(zero / zero);
        double nan = zero / zero;
        System.out.println(nan == nan);
        System.out.println(nan < 1.0 || nan > 1.0);
        System.out.println((int) 1e30 + " " + (int) -1e30 + " " + (int) nan);
        System.out.println((long) 1e30 + " " + (byte) 200 + " " + (short) 70000 + " " + (char) 65);
        System.out.println(-17 >> 2);
        System.out.println(-17 >>> 28);
        System.out.println(1 << 33);
        System.out.println(1L << 33);
    }
}
