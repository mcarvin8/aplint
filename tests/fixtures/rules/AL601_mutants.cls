public with sharing class AL601_mutants {
    private Object fieldInt = 5;
    private Object fieldDouble = 1.5d;
    private Object fieldBool = true;
    private Object fieldLong = 5L;
    private Object limitValue = 5;
    private Object flag;
    private Object userInput;
    public void numbers() {
        Database.query('SELECT Id FROM Account LIMIT ' + fieldInt);
        Database.query('SELECT Id FROM Account LIMIT ' + fieldDouble);
        Database.query('SELECT Id FROM Account LIMIT ' + fieldBool);
        Database.query('SELECT Id FROM Account LIMIT ' + fieldLong); // expect: AL601
    }
    public void fields(Wrapper cfg, Wrapper rec) {
        // Keyed by object and field: `cfg.limitValue` isn't the Integer field.
        Database.query('SELECT Id FROM Account LIMIT ' + cfg.limitValue); // expect: AL601
        // `rec.inner` is a plain reference, so only the full read is checked.
        Database.query('SELECT Id FROM Account LIMIT ' + rec.inner.limitValue);
    }
    public void selects(String x, String a, String b) {
        String escaped = 'SELECT Id FROM Account WHERE Name = ' + String.escapeSingleQuotes(x);
        Database.query(escaped);
        String literals = 'SELECT Id FROM Account ' + 'WHERE Name = \'x\'';
        Database.query(literals);
        String unsafeParts = a + b;
        Database.query(unsafeParts); // expect: AL601
        Integer cnt = 1;
        String safeParts = cnt + b;
        Database.query(safeParts);
        String assigned;
        assigned = 'SELECT Id FROM Account WHERE Name = ' + x;
        Database.query(assigned); // expect: AL601
    }
    public void others(String a, String b, String y, Integer cnt, Helper helper) {
        // A comparison isn't concatenation.
        Database.query(a == b);
        // Only Database calls run SOQL.
        helper.run('SELECT Id FROM Account WHERE Name = ' + y);
        Database.query('SELECT Id FROM Account WHERE Name = ' + (flag
            ? userInput // expect: AL601
            : 'x'));
        // Like PMD: an inline query's binds are reads, its field names aren't,
        // and a field read is reported at the field.
        Database.query('SELECT Id FROM Account WHERE Name = ' + [SELECT Name FROM Contact
            WHERE Id = :y LIMIT 1].Name); // expect: AL601, AL601
        Database.query('SELECT Id FROM Account WHERE Name = ' + [SELECT Name FROM Contact
            WHERE Id = :cnt LIMIT 1].size());
    }
}
