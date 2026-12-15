// PMD: Result instances in stateful class (7)
public class Example implements Database.Batchable<SObject>, Database.Stateful {
  private Database.DeleteResult deleteResult;  // expect: AL412
  private Database.EmptyRecycleBinResult emptyRecycleBinResult;  // expect: AL412
  private Database.LeadConvertResult leadConvertResult;  // expect: AL412
  private Database.MergeResult mergeResult;  // expect: AL412
  private Database.SaveResult saveResult;  // expect: AL412
  private Database.UndeleteResult undeleteResult;  // expect: AL412
  private Database.UpsertResult upsertResult;  // expect: AL412
  public Database.Querylocator start(Database.BatchableContext context) {
    return Database.getQueryLocator('SELECT Id FROM Account');
  }
  public void execute(Database.BatchableContext context, List<SObject> scope) {
  }
  public void finish(database.BatchableContext context) {
  }
}
// PMD: Result lists in stateful class (7)
public class Example implements Database.Batchable<SObject>, Database.Stateful {
  private List<Database.DeleteResult> deleteResults = new List<Database.DeleteResult>();  // expect: AL412
  private List<Database.EmptyRecycleBinResult> emptyRecycleBinResults = new List<Database.EmptyRecycleBinResult>();  // expect: AL412
  private List<Database.LeadConvertResult> leadConvertResults = new List<Database.LeadConvertResult>();  // expect: AL412
  private List<Database.MergeResult> mergeResults = new List<Database.MergeResult>();  // expect: AL412
  private List<Database.SaveResult> saveResults = new List<Database.SaveResult>();  // expect: AL412
  private List<Database.UndeleteResult> undeleteResults = new List<Database.UndeleteResult>();  // expect: AL412
  private List<Database.UpsertResult> upsertResults = new List<Database.UpsertResult>();  // expect: AL412
  public Database.Querylocator start(Database.BatchableContext context) {
    return Database.getQueryLocator('SELECT Id FROM Account');
  }
  public void execute(Database.BatchableContext context, List<SObject> scope) {
  }
  public void finish(database.BatchableContext context) {
  }
}
// PMD: Result sets in stateful class (7)
public class Example implements Database.Batchable<SObject>, Database.Stateful {
  private Set<Database.DeleteResult> deleteResults = new Set<Database.DeleteResult>();  // expect: AL412
  private Set<Database.EmptyRecycleBinResult> emptyRecycleBinResults = new Set<Database.EmptyRecycleBinResult>();  // expect: AL412
  private Set<Database.LeadConvertResult> leadConvertResults = new Set<Database.LeadConvertResult>();  // expect: AL412
  private Set<Database.MergeResult> mergeResults = new Set<Database.MergeResult>();  // expect: AL412
  private Set<Database.SaveResult> saveResults = new Set<Database.SaveResult>();  // expect: AL412
  private Set<Database.UndeleteResult> undeleteResults = new Set<Database.UndeleteResult>();  // expect: AL412
  private Set<Database.UpsertResult> upsertResults = new Set<Database.UpsertResult>();  // expect: AL412
  public Database.Querylocator start(Database.BatchableContext context) {
    return Database.getQueryLocator('SELECT Id FROM Account');
  }
  public void execute(Database.BatchableContext context, List<SObject> scope) {
  }
  public void finish(database.BatchableContext context) {
  }
}
// PMD: Result maps in stateful class (7)
public class Example implements Database.Batchable<SObject>, Database.Stateful {
  private Map<Id, Database.DeleteResult> deleteResults = new Map<Id, Database.DeleteResult>();  // expect: AL412
  private Map<Id, Database.EmptyRecycleBinResult> emptyRecycleBinResults = new Map<Id, Database.EmptyRecycleBinResult>();  // expect: AL412
  private Map<Id, Database.LeadConvertResult> leadConvertResults = new Map<Id, Database.LeadConvertResult>();  // expect: AL412
  private Map<Id, Database.MergeResult> mergeResults = new Map<Id, Database.MergeResult>();  // expect: AL412
  private Map<Id, Database.SaveResult> saveResults = new Map<Id, Database.SaveResult>();  // expect: AL412
  private Map<Id, Database.UndeleteResult> undeleteResults = new Map<Id, Database.UndeleteResult>();  // expect: AL412
  private Map<Id, Database.UpsertResult> upsertResults = new Map<Id, Database.UpsertResult>();  // expect: AL412
  public Database.Querylocator start(Database.BatchableContext context) {
    return Database.getQueryLocator('SELECT Id FROM Account');
  }
  public void execute(Database.BatchableContext context, List<SObject> scope) {
  }
  public void finish(database.BatchableContext context) {
  }
}
// PMD: Compliant example (0)
public class Example implements Database.Batchable<SObject>, Database.Stateful {
  List<StatefulResult> results = new List<StatefulResult>(); // Use a different custom type to persist state
  public Database.Querylocator start(Database.BatchableContext context) {
    return Database.getQueryLocator('SELECT Id FROM Account');
  }
  public void execute(Database.BatchableContext context, List<SObject> scope) {
    Database.SaveResult[] saveResults = Database.update(scope, false);
    for (Database.SaveResult result : saveResults) {
      results.add(new StatefulResult(result));
    }
  }
  public void finish(database.BatchableContext context) {
  }
}
// PMD: Transient result in stateful class (0)
public class Example implements Database.Batchable<SObject>, Database.Stateful {
  private transient Database.DeleteResult deleteResult;
  private transient Database.EmptyRecycleBinResult emptyRecycleBinResult;
  private transient Database.LeadConvertResult leadConvertResult;
  private transient Database.MergeResult mergeResult;
  private transient Database.SaveResult saveResult;
  private transient Database.UndeleteResult undeleteResult;
  private transient Database.UpsertResult upsertResult;
  public Database.Querylocator start(Database.BatchableContext context) {
    return Database.getQueryLocator('SELECT Id FROM Account');
  }
  public void execute(Database.BatchableContext context, List<SObject> scope) {
  }
  public void finish(database.BatchableContext context) {
  }
}
// PMD: Static results in stateful class (0)
public class Example implements Database.Batchable<SObject>, Database.Stateful {
  private static Database.DeleteResult deleteResult;
  private static Database.EmptyRecycleBinResult emptyRecycleBinResult;
  private static Database.LeadConvertResult leadConvertResult;
  private static Database.MergeResult mergeResult;
  private static Database.SaveResult saveResult;
  private static Database.UndeleteResult undeleteResult;
  private static Database.UpsertResult upsertResult;
  public Database.Querylocator start(Database.BatchableContext context) {
    return Database.getQueryLocator('SELECT Id FROM Account');
  }
  public void execute(Database.BatchableContext context, List<SObject> scope) {
  }
  public void finish(database.BatchableContext context) {
  }
}
// PMD: Results in non-stateful class. (0)
public class Example implements Database.Batchable<SObject> {
  private Database.DeleteResult deleteResult;
  private Database.EmptyRecycleBinResult emptyRecycleBinResult;
  private Database.LeadConvertResult leadConvertResult;
  private Database.MergeResult mergeResult;
  private Database.SaveResult saveResult;
  private Database.UndeleteResult undeleteResult;
  private Database.UpsertResult upsertResult;
  public Database.Querylocator start(Database.BatchableContext context) {
    return Database.getQueryLocator('SELECT Id FROM Account');
  }
  public void execute(Database.BatchableContext context, List<SObject> scope) {
  }
  public void finish(database.BatchableContext context) {
  }
}
// Extra case, checked against PMD 7.30.0.
public class Q3 implements Database.Batchable<SObject>, Database.Stateful {
    Database.SaveResult[] arr;  // expect: AL412
    public Database.SaveResult p { get; set; }  // expect: AL412
    final Database.UpsertResult u = null;  // expect: AL412
    public class Inner {
        Database.SaveResult innerRes;
    }
    Map<String, List<Database.DeleteResult>> nested;  // expect: AL412
    Database.SaveResultX x;  // expect: AL412
}
// Extra case, checked against PMD 7.30.0.
public class Q9 implements database.stateful {
    Database.SaveResult r;  // expect: AL412
    public class Inner implements Database.Stateful {
        Database.SaveResult innerRes;  // expect: AL412
    }
}
