public class AL408 {
    public class OnlyEquals {
        public Boolean equals(Object o) { return true; } // expect: AL408
    }
    public class OnlyHash {
        public Integer hashCode() { return 1; } // expect: AL408
    }
    public class Both {
        public Boolean equals(Object o) { return true; }
        public Integer hashCode() { return 1; }
    }
    public class Overload {
        public Boolean equals(Object a, Object b) { return true; }
    }
    public class TypedOverload {
        public Boolean equals(TypedOverload other) { return true; }
    }
}
