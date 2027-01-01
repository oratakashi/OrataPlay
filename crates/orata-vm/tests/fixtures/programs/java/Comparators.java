import java.util.ArrayList;
import java.util.Collections;
import java.util.Comparator;
import java.util.List;

public class Comparators {
    static class Person {
        final String name;
        final int age;

        Person(String name, int age) {
            this.name = name;
            this.age = age;
        }

        String name() {
            return name;
        }

        int age() {
            return age;
        }

        public String toString() {
            return name + ":" + age;
        }
    }

    public static void main(String[] args) {
        List<Person> people = new ArrayList<>();
        people.add(new Person("Dewi", 31));
        people.add(new Person("Budi", 25));
        people.add(new Person("Citra", 31));
        people.add(new Person("Agus", 40));
        people.sort(Comparator.comparingInt(Person::age));
        System.out.println(people);
        people.sort(Comparator.comparing(Person::name));
        System.out.println(people);
        people.sort(Comparator.comparingInt(Person::age).reversed().thenComparing(Person::name));
        System.out.println(people);
        Collections.sort(people, (a, b) -> a.name.length() - b.name.length());
        System.out.println(people);
        List<String> words = new ArrayList<>();
        Collections.addAll(words, "pisang", "apel", "Jeruk", "mangga");
        Collections.sort(words);
        System.out.println(words);
        words.sort(Collections.reverseOrder());
        System.out.println(words);
        words.sort(String::compareToIgnoreCase);
        System.out.println(words);
    }
}
