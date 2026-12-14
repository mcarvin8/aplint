public class AL407 {
    public void al407() { } // expect: AL407
    public AL407() { }
    public class Inner { void Inner() { } } // expect: AL407
}
