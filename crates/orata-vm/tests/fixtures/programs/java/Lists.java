import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.List;

public class Lists {
    public static void main(String[] args) {
        List<String> list = new ArrayList<>(Arrays.asList("c", "a", "b"));
        list.add(1, "z");
        list.set(0, "y");
        System.out.println(list + " " + list.indexOf("a") + " " + list.contains("q") + " " + list.subList(1, 3));
        list.remove("z");
        list.remove(0);
        System.out.println(list + " " + list.size() + " " + list.isEmpty());
        System.out.println(list.equals(Arrays.asList("a", "b")) + " " + list.hashCode());
        Collections.reverse(list);
        System.out.println(list + " " + Collections.max(list) + " " + Collections.min(list));
        String[] array = list.toArray(new String[0]);
        System.out.println(array.length + " " + Arrays.toString(array));
        int[] filled = new int[5];
        Arrays.fill(filled, 7);
        System.out.println(Arrays.toString(Arrays.copyOf(filled, 7)) + Arrays.toString(Arrays.copyOfRange(filled, 3, 6)));
        System.out.println(Collections.emptyList() + " " + Collections.singletonList(1));
    }
}
