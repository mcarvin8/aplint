public with sharing class AL601 {
    private static final String BASE = 'SELECT Id FROM Account';
    public List<Account> direct(String name) {
        return Database.query('SELECT Id FROM Account WHERE Name = \'' + name + '\''); // expect: AL601
    }
    public List<Account> viaVar(String name) {
        String q = 'SELECT Id FROM Account WHERE Name = \'' + name + '\'';
        return Database.query(q); // expect: AL601
    }
    public List<Account> appended(String name) {
        String q = 'SELECT Id FROM Account';
        q += ' WHERE Name = \'' + name + '\'';
        return Database.query(q); // expect: AL601
    }
    public List<Account> escaped(String name) {
        String safe = String.escapeSingleQuotes(name);
        return Database.query('SELECT Id FROM Account WHERE Name = \'' + safe + '\'');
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
        return Database.query('SELECT Id FROM Account WHERE Id = \'' + acc.Id + '\'');
    }
    public List<Account> recordField(Account acc) {
        return Database.query('SELECT Id FROM Account WHERE Name = \'' + acc.Name + '\''); // expect: AL601
    }
}
