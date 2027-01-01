public class Enums {
    enum Op {
        ADD("+") {
            int apply(int a, int b) {
                return a + b;
            }
        },
        MUL("*") {
            int apply(int a, int b) {
                return a * b;
            }
        };

        final String symbol;

        Op(String symbol) {
            this.symbol = symbol;
        }

        abstract int apply(int a, int b);
    }

    enum Color { RED, GREEN, BLUE }

    public static void main(String[] args) {
        for (Op op : Op.values()) {
            System.out.println(op + " " + op.symbol + " " + op.apply(6, 7) + " " + op.ordinal() + " " + op.getDeclaringClass().getSimpleName());
        }
        System.out.println(Color.valueOf("GREEN").name());
        System.out.println(Color.RED.compareTo(Color.BLUE));
        System.out.println(Color.valueOf("BLUE") == Color.BLUE);
        Color[] copy = Color.values();
        copy[0] = Color.BLUE;
        System.out.println(Color.values()[0]);
        try {
            Color.valueOf("PINK");
        } catch (IllegalArgumentException e) {
            System.out.println("tidak ada PINK");
        }
    }
}
