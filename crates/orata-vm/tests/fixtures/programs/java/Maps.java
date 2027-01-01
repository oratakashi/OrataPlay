import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.ArrayList;
import java.util.Map;
import java.util.Set;

public class Maps {
    public static void main(String[] args) {
        String text = "satu dua tiga dua satu dua empat lima enam tujuh delapan sembilan sepuluh sebelas";
        Map<String, Integer> counts = new HashMap<>();
        Map<String, Integer> ordered = new LinkedHashMap<>();
        for (String word : text.split(" ")) {
            counts.merge(word, 1, Integer::sum);
            ordered.put(word, ordered.getOrDefault(word, 0) + 1);
        }
        System.out.println(counts);
        System.out.println(ordered);
        Map<Integer, List<String>> byLength = new HashMap<>();
        for (String word : ordered.keySet()) {
            byLength.computeIfAbsent(word.length(), k -> new ArrayList<>()).add(word);
        }
        byLength.forEach((length, words) -> System.out.println(length + " " + words));
        ordered.remove("dua");
        ordered.put("dua", 9);
        for (Map.Entry<String, Integer> entry : ordered.entrySet()) {
            if (entry.getValue() > 1) {
                System.out.println(entry.getKey() + "=" + entry.getValue());
            }
        }
        Set<Integer> unique = new LinkedHashSet<>();
        for (int i = 0; i < 20; i++) {
            unique.add(i * i % 10);
        }
        System.out.println(unique);
    }
}
