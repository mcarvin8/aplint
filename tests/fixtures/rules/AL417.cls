public class Example {
    interface Key {}
    abstract class Base implements Key {
        public Integer hashCode() { return 1; }
    }
    Map<Key, String> field; // expect: AL417
    void run(Map<Key, Integer> input) { // expect: AL417
        Map<Key, Object> local; // expect: AL417
        Map<Base, Key> safe;
    }
}
