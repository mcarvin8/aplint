@IsTest
private class AL601_test {
    static List<Account> find(String name) {
        return Database.query('SELECT Id FROM Account WHERE Name = \'' + name + '\'');
    }
}
