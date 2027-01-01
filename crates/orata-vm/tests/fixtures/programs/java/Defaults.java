public class Defaults {
    interface Walker {
        default String move() {
            return "jalan";
        }

        String name();

        default String describe() {
            return name() + " " + move();
        }

        static String kind() {
            return "pejalan";
        }
    }

    interface Swimmer {
        default String move() {
            return "renang";
        }
    }

    static class Duck implements Walker, Swimmer {
        public String name() {
            return "bebek";
        }

        public String move() {
            return Walker.super.move() + " dan " + Swimmer.super.move();
        }
    }

    static class Cat implements Walker {
        public String name() {
            return "kucing";
        }
    }

    public static void main(String[] args) {
        Walker[] walkers = {new Duck(), new Cat()};
        for (Walker walker : walkers) {
            System.out.println(walker.describe());
        }
        System.out.println(Walker.kind());
    }
}
