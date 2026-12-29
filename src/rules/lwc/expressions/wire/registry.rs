// Restricted Lightning exports from @salesforce/eslint-config-lwc 4.1.2 base.js.
// MIT LICENSE
//
// Copyright (c) 2018, Salesforce.com, Inc.
// All rights reserved.
//
// Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the "Software"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:
//
// The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.
//
// THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.
pub(super) fn restricted(module: &str, export: &str) -> bool {
    match module {
        "lightning/analyticsWaveApi" => matches!(
            export,
            "executeQuery"
                | "getActions"
                | "getAnalyticsLimits"
                | "getDataConnector"
                | "getDataConnectors"
                | "getDataConnectorSourceFields"
                | "getDataConnectorSourceObject"
                | "getDataConnectorSourceObjectDataPreviewWithFields"
                | "getDataConnectorStatus"
                | "getDataConnectorTypes"
                | "getDataflowJob"
                | "getDataflowJobNode"
                | "getDataflowJobNodes"
                | "getDataflowJobs"
                | "getDataflows"
                | "getDataset"
                | "getDatasets"
                | "getDatasetVersion"
                | "getDatasetVersions"
                | "getDependencies"
                | "getRecipe"
                | "getRecipeNotification"
                | "getRecipes"
                | "getReplicatedDataset"
                | "getReplicatedDatasets"
                | "getReplicatedFields"
                | "getSchedule"
                | "getSecurityCoverageDatasetVersion"
                | "getWaveFolders"
                | "getWaveTemplate"
                | "getWaveTemplateConfig"
                | "getWaveTemplateReleaseNotes"
                | "getWaveTemplates"
                | "getXmd"
        ),
        "lightning/messageService" => matches!(export, "MessageContext"),
        "lightning/navigation" => matches!(export, "CurrentPageReference"),
        "lightning/uiAppsApi" => matches!(export, "getNavItems"),
        "lightning/uiListApi" => matches!(export, "getListUi"),
        "lightning/uiListsApi" => matches!(export, "getListInfoByName" | "getListInfosByName"),
        "lightning/uiObjectInfoApi" => matches!(
            export,
            "getObjectInfo"
                | "getObjectInfos"
                | "getPicklistValues"
                | "getPicklistValuesByRecordType"
        ),
        "lightning/uiRecordApi" => matches!(
            export,
            "getRecord" | "getRecords" | "getRecordCreateDefaults" | "getRecordUi"
        ),
        "lightning/uiRelatedListApi" => matches!(
            export,
            "getRelatedListCount"
                | "getRelatedListInfo"
                | "getRelatedListInfoBatch"
                | "getRelatedListRecords"
                | "getRelatedListRecordsBatch"
                | "getRelatedListsInfo"
        ),
        _ => false,
    }
}
