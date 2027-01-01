public class Bits {
    public static void main(String[] args) {
        int x = 0xCAFEBABE;
        System.out.println(Integer.toHexString(x));
        System.out.println(Integer.toBinaryString(x));
        System.out.println(Integer.bitCount(x) + " " + Integer.numberOfLeadingZeros(1) + " " + Integer.numberOfTrailingZeros(8));
        System.out.println(Integer.rotateLeft(x, 8) + " " + Integer.highestOneBit(100));
        System.out.println(Long.toHexString(-1L) + " " + Long.bitCount(-1L));
        System.out.println(Integer.MAX_VALUE + 1);
        System.out.println(Long.MAX_VALUE + 1);
        System.out.println(Math.abs(Integer.MIN_VALUE));
        System.out.println(Integer.toString(-255, 16) + " " + Integer.parseInt("-ff", 16) + " " + Long.parseLong("-9223372036854775808"));
        try {
            Math.addExact(Integer.MAX_VALUE, 1);
        } catch (ArithmeticException e) {
            System.out.println(e.getMessage());
        }
        try {
            Math.multiplyExact(1L << 40, 1L << 40);
        } catch (ArithmeticException e) {
            System.out.println(e.getMessage());
        }
        try {
            Integer.parseInt("12x");
        } catch (NumberFormatException e) {
            System.out.println(e.getMessage());
        }
        System.out.println(Math.floorDiv(-7, 2) + " " + Math.floorMod(-7, 2));
    }
}
