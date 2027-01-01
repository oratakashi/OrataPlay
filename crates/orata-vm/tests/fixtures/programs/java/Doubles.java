public class Doubles {
    public static void main(String[] args) {
        double[] values = {0.0, -0.0, 1.0, 0.1, 100.0, 1234567.0, 12345678.0, 0.001, 0.0001, 1.0 / 3, 2.0 / 3,
            1e21, 1e-10, -123.456, Double.MAX_VALUE, Math.PI, 4.35 * 100};
        for (double v : values) {
            System.out.println(v);
        }
        float[] floats = {0.1f, 1.5f, 1.0f / 3, 3.4e38f, 1e7f, 1.23456789f};
        for (float v : floats) {
            System.out.println(v);
        }
        System.out.println(Math.sqrt(2) + " " + Math.pow(2, 10) + " " + Math.floor(-1.5) + " " + Math.ceil(-1.5));
        System.out.println(Math.round(-2.5) + " " + Math.round(2.5) + " " + Math.round(2.4f));
        System.out.println(Math.max(-0.0, 0.0) + " " + Math.min(-0.0, 0.0) + " " + Math.max(Double.NaN, 1));
        System.out.println(Double.compare(0.0, -0.0) + " " + Double.valueOf(Double.NaN).equals(Double.NaN));
        System.out.println(Double.parseDouble("3.25e2") + " " + Float.parseFloat("-2.5"));
        System.out.println(Double.doubleToLongBits(1.5) + " " + Float.floatToIntBits(1.5f));
        System.out.println(0.1f + 0.2f);
        System.out.println(0.1 + 0.2);
    }
}
