// PMD: Schedulable class doesn't need check for open redirect (0)
public class Foo1 implements Queueable {
    public PageReference redirect() {
        return new PageReference(test1 + 'something later');
    }
}
// PMD: PageReference open redirect with unsafe variable concatenation (1)
public class Foo2 {
    public PageReference redirect() {
        return new PageReference(test1 + 'something later');  // expect: AL609
    }
}
// PMD: PageReference open redirect with variable (1)
public class Foo3 {
    public PageReference redirect() {
        return new PageReference(test);  // expect: AL609
    }
}
// PMD: PageReference open redirect with variable that comes from a literal (0)
public class Foo4 {
    public PageReference redirect() {
        String test = 'hardcoded value here';
        return new PageReference(test);
    }
}
// PMD: PageReference open redirect with variable concatenation (0)
public class Foo5 {
    public void redirect() {
        PageReference newTestPage = new PageReference('https://www.apex.com/myVFPage' + test);
    }
}
// PMD: PageReference open redirect with variable concatenation obtained from a literal (0)
public class Foo6 {
    public void redirect() {
        String test = 'hardcoded';
        PageReference newTestPage = new PageReference(test + 'something later');
    }
}
// PMD: PageReference redirect to literal (0)
public class Foo7 {
    public PageReference redirect() {
        return new PageReference('/apex/myVFPage');
    }
}
// PMD: PageReference redirect in test class should be ignored (0)
@isTest
public class Foo8 {
    public PageReference redirect() {
        return new PageReference(test);
    }
}
// PMD: PageReference redirect in test method should be ignored (0)
public class Foo9 {
    static testMethod void redirect() {
        PageReference pr = new PageReference(test1 + 'something later');
    }
}
// PMD: PageReference to a literal field (0)
public class Foo10 {
    String test1 = 'string';
    PageReference pr = new PageReference(test1);
    static PageReference redirect() {
        return pr;
    }
}
// PMD: Safe pageReference as a field (0)
public class Foo11 {
    String test1 = '';
    PageReference pr = new PageReference('/' + test1);
    static PageReference redirect() {
        return pr;
    }
}
// PMD: Unsafe pageReference object (1)
public class Foo12 {
    static PageReference redirect(String otherStuff) {
        String test1 = otherStuff + '/';
        PageReference pr = new PageReference(test1);  // expect: AL609
        return pr;
    }
}
// PMD: Safe pageReference object (0)
public class Foo13 {
    static PageReference redirect(String otherStuff) {
        String test1 = '/' + otherStuff;
        PageReference pr = new PageReference(test1);
        return pr;
    }
}
// PMD: Safe pageReference object concatenation (0)
public class Foo14 {
    static PageReference redirect(String otherStuff) {
        String test1;
        test1 = '/' + otherStuff;
        PageReference pr = new PageReference(test1);
        return pr;
    }
}
// PMD: Static link pageReference object (0)
public class Foo15 {
    private static final String EMAILAUTHOR_URL = '/_ui/core/email/author/EmailAuthor';
    static PageReference redirect() {
        return new PageReference(EMAILAUTHOR_URL);
    }
}
// aplint: more cases. Assigning a plain literal doesn't make a variable safe
// (only declaring with one does); `this.x` is named like `x`.
public class Foo16 {
    String url;
    static PageReference redirect(String other) {
        String a;
        a = '/home';
        PageReference p1 = new PageReference(a); // expect: AL609
        PageReference p2 = new PageReference(this.url); // expect: AL609
        PageReference p3 = new PageReference(other + '/' + a); // expect: AL609
        PageReference p4 = new PageReference(getUrl());
        PageReference p5 = new System.PageReference(other);
        return new PageReference((other)); // expect: AL609
    }
}
