// PMD: #1396 Class with javadoc (0)
/**
 * Class comment
 */
public class SomeClass {
    /**
     * Comment
     */
    public void doSomething() {
        System.debug('hello world');
    }
    /** Field comment */
    private String field;
}
// Extra case: 20 public methods reach the default minimum of 20.
public class Many {  // expect: AL307
    public void m0() { }
    public void m1() { }
    public void m2() { }
    public void m3() { }
    public void m4() { }
    public void m5() { }
    public void m6() { }
    public void m7() { }
    public void m8() { }
    public void m9() { }
    public void m10() { }
    public void m11() { }
    public void m12() { }
    public void m13() { }
    public void m14() { }
    public void m15() { }
    public void m16() { }
    public void m17() { }
    public void m18() { }
    public void m19() { }
}
