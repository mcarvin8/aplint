// PMD: Short ctor and method (0)
public class Foo1 {
    Foo() {
        // Comment not counted
        foo();
    }
    void foo() {
        // Comment not counted
        bar();
    }
}
// Extra case: a method of 40 statements reaches the default methodReportLevel.
public class Long {
    void long() {  // expect: AL309
        foo0();
        foo1();
        foo2();
        foo3();
        foo4();
        foo5();
        foo6();
        foo7();
        foo8();
        foo9();
        foo10();
        foo11();
        foo12();
        foo13();
        foo14();
        foo15();
        foo16();
        foo17();
        foo18();
        foo19();
        foo20();
        foo21();
        foo22();
        foo23();
        foo24();
        foo25();
        foo26();
        foo27();
        foo28();
        foo29();
        foo30();
        foo31();
        foo32();
        foo33();
        foo34();
        foo35();
        foo36();
        foo37();
        foo38();
    }
}
