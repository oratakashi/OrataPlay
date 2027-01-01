package java.lang;

public final class Math {
    public static final double PI = 3.141592653589793;
    public static final double E = 2.718281828459045;

    private Math() {}

    public static native double sqrt(double x);

    public static native double pow(double x, double y);

    public static native double floor(double x);

    public static native double ceil(double x);

    public static int abs(int x) {
        return x < 0 ? -x : x;
    }

    public static long abs(long x) {
        return x < 0 ? -x : x;
    }

    public static float abs(float x) {
        return x <= 0.0f ? 0.0f - x : x;
    }

    public static double abs(double x) {
        return x <= 0.0 ? 0.0 - x : x;
    }

    public static int max(int a, int b) {
        return a >= b ? a : b;
    }

    public static int min(int a, int b) {
        return a <= b ? a : b;
    }

    public static long max(long a, long b) {
        return a >= b ? a : b;
    }

    public static long min(long a, long b) {
        return a <= b ? a : b;
    }

    public static double max(double a, double b) {
        if (a != a) {
            return a;
        }
        if (a == 0.0 && b == 0.0 && Double.doubleToRawLongBits(a) != 0) {
            return b;
        }
        return a >= b ? a : b;
    }

    public static double min(double a, double b) {
        if (a != a) {
            return a;
        }
        if (a == 0.0 && b == 0.0 && Double.doubleToRawLongBits(b) != 0) {
            return b;
        }
        return a <= b ? a : b;
    }

    public static float max(float a, float b) {
        return (float) max((double) a, (double) b);
    }

    public static float min(float a, float b) {
        return (float) min((double) a, (double) b);
    }

    public static long round(double x) {
        long whole = (long) floor(x);
        return x - whole >= 0.5 && whole != Long.MAX_VALUE ? whole + 1 : whole;
    }

    public static int round(float x) {
        long value = round((double) x);
        return (int) max(Integer.MIN_VALUE, min(Integer.MAX_VALUE, value));
    }

    public static int floorDiv(int a, int b) {
        int quotient = a / b;
        return (a % b != 0 && (a ^ b) < 0) ? quotient - 1 : quotient;
    }

    public static long floorDiv(long a, long b) {
        long quotient = a / b;
        return (a % b != 0 && (a ^ b) < 0) ? quotient - 1 : quotient;
    }

    public static int floorMod(int a, int b) {
        int rest = a % b;
        return (rest != 0 && (rest ^ b) < 0) ? rest + b : rest;
    }

    public static long floorMod(long a, long b) {
        long rest = a % b;
        return (rest != 0 && (rest ^ b) < 0) ? rest + b : rest;
    }

    public static int addExact(int a, int b) {
        int result = a + b;
        if (((a ^ result) & (b ^ result)) < 0) {
            throw new ArithmeticException("integer overflow");
        }
        return result;
    }

    public static long addExact(long a, long b) {
        long result = a + b;
        if (((a ^ result) & (b ^ result)) < 0) {
            throw new ArithmeticException("long overflow");
        }
        return result;
    }

    public static int subtractExact(int a, int b) {
        int result = a - b;
        if (((a ^ b) & (a ^ result)) < 0) {
            throw new ArithmeticException("integer overflow");
        }
        return result;
    }

    public static int multiplyExact(int a, int b) {
        long result = (long) a * b;
        if ((int) result != result) {
            throw new ArithmeticException("integer overflow");
        }
        return (int) result;
    }

    public static long multiplyExact(long a, long b) {
        long result = a * b;
        if (a != 0 && (result / a != b || (a == -1 && b == Long.MIN_VALUE))) {
            throw new ArithmeticException("long overflow");
        }
        return result;
    }

    public static int negateExact(int a) {
        return subtractExact(0, a);
    }

    public static int toIntExact(long a) {
        if ((int) a != a) {
            throw new ArithmeticException("integer overflow");
        }
        return (int) a;
    }
}
