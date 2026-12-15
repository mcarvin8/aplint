// PMD: URL parameter in return statement (1)
public class Foo1 {
    public String test1() {
        return ApexPages.currentPage().getParameters().get('foo');  // expect: AL610
    }
}
// PMD: Safe cast to ID (0)
public class Foo2 {
    public ID test1() {
        return ApexPages.currentPage().getParameters().get('foo');
    }
}
// PMD: Safe ID concatenation (0)
public class Foo3 {
    public String test1() {
        ID bas = ApexPages.currentPage().getParameters().get('foo');
        return 'text' + bas;
    }
}
// PMD: Safe ID (0)
public class Foo4 {
    public void test1() {
        ID bas = yoyo(ApexPages.currentPage().getParameters().get('foo'));
    }
}
// PMD: URL parameter in return statement concatenation (1)
public class Foo5 {
    public String test1() {
        return 'text' + ApexPages.currentPage().getParameters().get('foo');  // expect: AL610
    }
}
// PMD: URL parameter used without being escaped in return statement (1)
public class Foo6 {
    public String test1() {
        String bas = ApexPages.currentPage().getParameters().get('foo');
        return bas;  // expect: AL610
    }
}
// PMD: URL parameter used without being escaped in return statement concatenation (1)
public class Foo7 {
    public String test1() {
        String bas = ApexPages.currentPage().getParameters().get('foo');
        return 'text' + bas;  // expect: AL610
    }
}
// PMD: URL parameter used without being escaped in return statement concatenation 2 (1)
public class Foo8 {
    public String test1() {
        String bas = ApexPages.currentPage().getParameters().get('foo');
        return 'text' + bas + 'ttt';  // expect: AL610
    }
}
// PMD: Safe URL parameter cast to Integer (0)
public class Foo9 {
    public Integer test1() {
        return Integer.valueOf(ApexPages.currentPage().getParameters().get('foo'));
    }
}
// PMD: URL parameter used without being escaped 1 (1)
public class Foo10 {
    public void test1() {
        String baz, bas;
        bas = ApexPages.currentPage().getParameters().get('foo');
        baz = bas;  // expect: AL610
    }
}
// PMD: URL parameter passed to escaping function (0)
public class Foo11 {
    public void test1() {
        String baz, bas;
        bas = ApexPages.currentPage().getParameters().get('foo');
        ESAPI.encoder().SFDC_HTMLENCODE(bas);
    }
}
// PMD: URL parameter passed to a function without being escaped (1)
public class Foo12 {
    public void test1() {
        String baz, bas;
        bas = ApexPages.currentPage().getParameters().get('foo');
        foo(bas);  // expect: AL610
    }
}
// PMD: URL parameter passed to escaping function and then assigned (0)
public class Foo13 {
    public void test1() {
        String baz, bas;
        bas = ApexPages.currentPage().getParameters().get('foo');
        baz = ESAPI.encoder().SFDC_HTMLENCODE(bas);
    }
}
// PMD: URL parameter passed to a function and then assigned (1)
public class Foo14 {
    public void test1() {
        String baz, bas;
        bas = ApexPages.currentPage().getParameters().get('foo');
        baz = foo(bas);  // expect: AL610
    }
}
// PMD: URL parameter used without being escaped 2 (1)
public class Foo15 {
    public void test1() {
        String foo = ApexPages.currentPage().getParameters().get('foo');
        String bar = foo;  // expect: AL610
    }
}
// PMD: URL parameter concatenation used without being escaped (1)
public class Foo16 {
    public void test1() {
        String baz = 'baz';
        String foo = ApexPages.currentPage().getParameters().get('foo');
        String bar = foo + baz;  // expect: AL610
    }
}
// PMD: URL parameter concatenation used without being escaped (1)
public class Foo17 {
    public void test1() {
        String foo = ApexPages.currentPage().getParameters().get('foo');
        String bar = 'baz' + foo;  // expect: AL610
    }
}
// PMD: URL parameter passed to a function (1)
public class Foo18 {
    public void test1() {
        foo(ApexPages.currentPage().getParameters().get('foo'));  // expect: AL610
    }
}
// PMD: Safe URL parameter passed to a function (0)
public class Foo19 {
    public void test1() {
        foo(ESAPI.encoder().SFDC_HTMLENCODE(ApexPages.currentPage().getParameters().get('foo')));
    }
}
// PMD: URL parameter passed to a function with variable declaration (1)
public class Foo20 {
    public void test1() {
        String baz = foo(ApexPages.currentPage().getParameters().get('foo'));  // expect: AL610
    }
}
// PMD: Safe URL parameter passed to a function with variable declaration (0)
public class Foo21 {
    public void test1() {
        String baz = foo(ESAPI.encoder().SFDC_HTMLENCODE(ApexPages.currentPage().getParameters().get('foo')));
    }
}
// PMD: URL parameter concatenated with variable (1)
public class Foo22 {
    public void test1() {
        String bar = 'foo' + ApexPages.currentPage().getParameters().get('foo');  // expect: AL610
    }
}
// PMD: Safe URL parameter concatenated with variable (0)
public class Foo23 {
    public void test1() {
        String bar = 'foo' + ESAPI.encoder().SFDC_HTMLENCODE(ApexPages.currentPage().getParameters().get('foo'));
    }
}
// PMD: URL parameter type casting is a safety check (0)
public class Foo24 {
    public void test1() {
        String baz, bas;
        bas = ApexPages.currentPage().getParameters().get('foo');
        baz = Integer.valueOf(bas);
    }
}
// PMD: IsNotBlank check (0)
public class Foo25 {
    public void test1() {
        String baz, bas;
        bas = ApexPages.currentPage().getParameters().get('foo');
        boolean isNotBlank = String.isNotBlank(bas);
    }
}
// PMD: URL parameter type empty check (0)
public class Foo26 {
    public void test1() {
        String baz, bas;
        bas = ApexPages.currentPage().getParameters().get('foo');
        boolean isEmpty = String.isEmpty(bas);
    }
}
// PMD: URL parameter type empty check (0)
public class Foo27 {
    public void test1() {
        boolean isEmpty = String.isEmpty(ApexPages.currentPage().getParameters().get('foo'));
    }
}
// PMD: URL parameter method passing (1)
public class Foo28 {
    public void test1() {
        String baz, bas;
        bas = ApexPages.currentPage().getParameters().get('foo');
        baz = incorrectEscaping(bas);  // expect: AL610
    }
}
// PMD: URL parameter var not getting confused with member var (0)
public class Foo29 {
    public void test1(Object obj) {
        String baz, bas;
        bas = ApexPages.currentPage().getParameters().get('foo');
        baz = obj.bas;
    }
}
// PMD: Casting applied to a variable (0)
public class Foo30 {
    public void test1() {
        String bas;
        bas = ApexPages.currentPage().getParameters().get('foo');
        ID baz = ID.valueOf(bas);
        Boolean jj = Boolean.valueOf(bas);
    }
}
// PMD: Casting applied to a method call (0)
public class Foo31 {
    public void test1() {
        ID baz = ID.valueOf(ApexPages.currentPage().getParameters().get('foo'));
        Boolean jj = Boolean.valueOf(ApexPages.currentPage().getParameters().get('foo'));
    }
}
// PMD: URL parameter method passing (0)
public class Foo32 {
    public void test1() {
        String baz, bas;
        bas = ApexPages.currentPage().getParameters().get('foo');
        baz = String.escapeHtml4(bas);
    }
}
// aplint: more cases. Fields, nested classes, and only a call's first
// variable argument is checked.
public class Foo33 {
    String p = ApexPages.currentPage().getParameters().get('p');
    public void test1(String x) {
        foo(x, p);
        foo(p, x); // expect: AL610
        if (String.isBlank(p) || bar(p)) { // expect: AL610
            x = 'a' + (p + 'b'); // expect: AL610
        }
    }
    class Inner {
        String q = ApexPages.currentPage().getParameters().get('q');
        void m() {
            render(q); // expect: AL610
            render(p);
        }
    }
}
