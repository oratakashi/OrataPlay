import java.util.ArrayList;
import java.util.ConcurrentModificationException;
import java.util.HashMap;
import java.util.Iterator;
import java.util.List;
import java.util.Map;
import java.util.NoSuchElementException;

public class FailFast {
    public static void main(String[] args) {
        List<Integer> list = new ArrayList<>();
        for (int i = 0; i < 10; i++) {
            list.add(i);
        }
        try {
            for (Integer value : list) {
                if (value == 2) {
                    list.add(99);
                }
            }
        } catch (ConcurrentModificationException e) {
            System.out.println("CME list " + list.size());
        }
        for (Iterator<Integer> it = list.iterator(); it.hasNext(); ) {
            if (it.next() % 2 == 0) {
                it.remove();
            }
        }
        System.out.println(list);
        Map<String, Integer> map = new HashMap<>();
        map.put("a", 1);
        map.put("b", 2);
        map.put("c", 3);
        try {
            for (String key : map.keySet()) {
                map.put(key + "x", 0);
            }
        } catch (ConcurrentModificationException e) {
            System.out.println("CME map");
        }
        try {
            new ArrayList<String>().iterator().next();
        } catch (NoSuchElementException e) {
            System.out.println("kosong");
        }
        try {
            list.get(100);
        } catch (IndexOutOfBoundsException e) {
            System.out.println(e.getMessage());
        }
    }
}
