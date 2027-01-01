import java.util.HashSet;
import java.util.Objects;
import java.util.Set;

public class Equality {
    static final class Point {
        final int x;
        final int y;

        Point(int x, int y) {
            this.x = x;
            this.y = y;
        }

        @Override
        public boolean equals(Object other) {
            return other instanceof Point && ((Point) other).x == x && ((Point) other).y == y;
        }

        @Override
        public int hashCode() {
            return Objects.hash(x, y);
        }
    }

    public static void main(String[] args) {
        Set<Point> points = new HashSet<>();
        for (int i = 0; i < 100; i++) {
            points.add(new Point(i % 10, i % 5));
        }
        System.out.println(points.size());
        System.out.println(points.contains(new Point(3, 3)));
        System.out.println(points.contains(new Point(3, 4)));
        Integer a = 127, b = 127, c = 128, d = 128;
        System.out.println((a == b) + " " + (c == d) + " " + c.equals(d));
        String literal = "orata";
        String built = new String(new char[] {'o', 'r', 'a', 't', 'a'});
        System.out.println((literal == built) + " " + literal.equals(built) + " " + (literal == built.intern()));
        System.out.println(new Point(1, 2).hashCode());
        System.out.println(new Object().equals(new Object()));
    }
}
