public class Bridges {
    interface Maker<T> {
        T make(T seed);
    }

    static class Base {
        Object value() {
            return "base";
        }
    }

    static class Derived extends Base {
        @Override
        String value() {
            return "derived";
        }
    }

    static class Doubler implements Maker<Integer> {
        public Integer make(Integer seed) {
            return seed * 2;
        }
    }

    static class Shout implements Maker<String>, Comparable<Shout> {
        public String make(String seed) {
            return seed.toUpperCase() + "!";
        }

        public int compareTo(Shout other) {
            return 0;
        }
    }

    static <T> T twice(Maker<T> maker, T seed) {
        return maker.make(maker.make(seed));
    }

    public static void main(String[] args) {
        Base base = new Derived();
        System.out.println(base.value());
        System.out.println(twice(new Doubler(), 21));
        System.out.println(twice(new Shout(), "hai"));
        @SuppressWarnings("unchecked")
        Maker<Object> raw = (Maker<Object>) (Maker<?>) new Doubler();
        try {
            raw.make("bukan angka");
        } catch (ClassCastException e) {
            System.out.println("ClassCastException");
        }
    }
}
