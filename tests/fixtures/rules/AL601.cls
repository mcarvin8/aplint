public with sharing class AL601 {
    private static final String BASE = 'SELECT Id FROM Account';
    public List<Account> direct(String name) {
        return Database.query('SELECT Id FROM Account WHERE Name = \'' + name + '\''); // expect: AL601
    }
    public List<Account> viaVar(String name) {
        String q1 = 'SELECT Id FROM Account WHERE Name = \'' + name + '\'';
        return Database.query(q1); // expect: AL601
    }
    public List<Account> appended(String name) {
        // Like PMD: q2 starts as a SELECT literal, so appending to it isn't tracked.
        String q2 = 'SELECT Id FROM Account';
        q2 += ' WHERE Name = \'' + name + '\'';
        return Database.query(q2);
    }
    public List<Account> escaped(String name) {
        String safe = String.escapeSingleQuotes(name);
        return Database.query('SELECT Id FROM Account WHERE Name = \'' + safe + '\'');
    }
    public List<Account> escapedInline(String name) {
        return Database.query('SELECT Id FROM Account WHERE Name = \'' + String.escapeSingleQuotes(name) + '\'');
    }
    public List<Account> typed(Integer lim, Id recId) {
        return Database.query(BASE + ' WHERE Id = \'' + recId + '\' LIMIT ' + lim);
    }
    public List<Account> binds(String name) {
        return Database.query('SELECT Id FROM Account WHERE Name = :name');
    }
    public Integer counted(String f) {
        return Database.countQuery('SELECT COUNT() FROM Account WHERE ' + f); // expect: AL601
    }
    public List<Account> recordId(Account acc) {
        return Database.query('SELECT Id FROM Account WHERE Id = \'' + acc.Id + '\''); // expect: AL601
    }
    public List<Account> joined(List<String> fields, Boolean one) {
        return Database.query('SELECT ' + String.join(fields, ',') + ' FROM Account' + (one ? ' LIMIT 1' : ''));
    }
    public List<Account> wrapped(String f) {
        return Database.query('SELECT Id FROM Account WHERE ' + clean(f)); // expect: AL601
    }
    private String clean(String s) { return s; }
    public class Inner {
        public List<Account> m(String s) {
            return Database.query('SELECT Id FROM Account WHERE Name = ' + s); // expect: AL601
        }
    }
}
