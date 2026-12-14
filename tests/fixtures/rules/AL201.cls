public class AL201 {
    public class inner { } // expect: AL201
    public interface Good_Name { }
    public enum bad_enum { A } // expect: AL201
}
