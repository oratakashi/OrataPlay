public class Shapes {
    static abstract class Shape {
        abstract int area();

        public String toString() {
            return getClass().getSimpleName() + " " + area();
        }
    }

    static class Square extends Shape {
        final int side;

        Square(int side) {
            this.side = side;
        }

        int area() {
            return side * side;
        }
    }

    static class Labeled extends Square {
        Labeled(int side) {
            super(side);
        }

        public String toString() {
            return "berlabel " + super.toString();
        }
    }

    static class Rect extends Shape {
        int area() {
            return 12;
        }
    }

    public static void main(String[] args) {
        Shape[] shapes = {new Square(3), new Labeled(4), new Rect()};
        int total = 0;
        for (Shape shape : shapes) {
            System.out.println(shape);
            total += shape.area();
        }
        System.out.println(total);
        System.out.println(shapes[1] instanceof Square);
        System.out.println(shapes[2] instanceof Square);
        System.out.println(shapes.getClass().getSimpleName());
    }
}
