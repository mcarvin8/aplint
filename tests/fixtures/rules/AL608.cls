// PMD: Add error variable with escape false (1)
public class Foo1 {
    public void test1(String bad) {
        acc.addError(bad, false);  // expect: AL608
    }
}
// PMD: Add error literal with escape false (0)
public class Foo2 {
    public void test1() {
        acc.addError('something else', false);
    }
}
// PMD: Add error literal and variable with escape false (1)
public class Foo3 {
    public void test1() {
        acc.addError('something else' + bad, false);  // expect: AL608
    }
}
// PMD: Add error variable with escape false in nested class (1)
public class Foo4 {
    class MyNestedClass {
        public void test1(String bad) {
            acc.addError(bad, false);  // expect: AL608
        }
    }
}
// aplint: more cases (PMD's AST: receivers made of names are not variables).
public class Foo5 {
    public void test1(String bad, List<Account> records) {
        records[0].addError(bad, false); // expect: AL608, AL608
        acc.addError(rec.Name, FALSE); // expect: AL608
        acc.addError(String.format(tpl, new List<Object>{ name }), false); // expect: AL608, AL608
        acc.addError(bad, true);
        acc.addError(bad);
        acc.addError(bad, escape);
        acc.addError(Label.Error_Text, false); // expect: AL608
    }
}
@IsTest
public class Foo6 {
    public void test1(String bad) {
        acc.addError(bad, false);
    }
}
public class Foo7 implements Database.Batchable<SObject> {
    public void test1(String bad) {
        acc.addError(bad, false);
    }
}
