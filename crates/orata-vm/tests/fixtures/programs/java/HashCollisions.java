import java.util.HashMap;
import java.util.Map;

public class HashCollisions {
    static final class Key {
        final int id;

        Key(int id) {
            this.id = id;
        }

        public boolean equals(Object other) {
            return other instanceof Key && ((Key) other).id == id;
        }

        public int hashCode() {
            return id % 3;
        }
    }

    public static void main(String[] args) {
        Map<Key, Integer> map = new HashMap<>();
        for (int i = 0; i < 200; i++) {
            map.put(new Key(i), i * i);
        }
        System.out.println(map.size() + " " + map.get(new Key(150)) + " " + map.get(new Key(500)));
        for (int i = 0; i < 200; i += 2) {
            map.remove(new Key(i));
        }
        long sum = 0;
        for (int value : map.values()) {
            sum += value;
        }
        System.out.println(map.size() + " " + sum + " " + map.containsKey(new Key(4)) + " " + map.containsValue(25));
        Map<String, Integer> same = new HashMap<>();
        same.put("Aa", 1);
        same.put("BB", 2);
        same.put("AaAa", 3);
        same.put("BBBB", 4);
        same.put("AaBB", 5);
        System.out.println(same);
        same.put("Aa", 10);
        System.out.println(same.remove("BB") + " " + same);
    }
}
