public class ParentExample {
    interface Parent {}
    interface Child extends Parent {}
    abstract class A implements Child {}
    abstract class B extends A {
        public Boolean equals(Object other) { return true; }
    }
    Map<Parent, Integer> values; // expect: AL417
    Map<Child, Integer> more; // expect: AL417
}
