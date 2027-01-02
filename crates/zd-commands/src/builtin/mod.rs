//! The engine's own commands. Strings (workstream 6): create, vertex edits, grade, offset, drape,
//! elevation, reverse, close, split, join, smooth and filter. Exchange (workstream 4): strings in
//! from DXF and CSV, objects out to DXF and CSV. Deswik drawings in (decision 0036), Spry projects in (decision 0039),
//! and closed surfaces an import couldn't make solids fixed by repair (decision 0040).

mod app_library;
mod attributes;
mod scripts;
mod table_script;
mod table_analyse;
mod table_build;
mod table_inputs;
mod table_csv_mapping;
mod table_schema;
mod table_schema_text;
mod update_records;
mod benches;
mod blocks;
mod build;
mod compare;
mod deswik;
mod exchange;
mod face;
mod grid;
mod interrogate;
mod layer;
pub(crate) mod object;
mod project;
mod ramp;
mod seam;
mod sheet;
mod solid;
mod spry;
mod string;
mod strips;
mod surface;
mod workflow;
mod dataflow;
pub mod parameter_rows;
mod parameters_new;
pub mod parameters_split;
mod reserves_run;
mod formulas;
mod from_surfaces;
mod surface_compare;
mod surface_merge;
mod trim_in_plan;
mod surface_triangulate;
mod starter;
mod plant;
mod plant_made;
mod washability;
mod waste_allocation;
mod table_setup;
mod table_take_in;
mod moves;
mod take_again;
mod row_dataflows;
pub(crate) mod case_state;
mod read_by;
mod setup_view;
mod object_script;
mod recipe;
mod template;
mod template_names;
mod template_structure;
mod ranges;
mod table_fields;
mod table_import;
mod schedule;
mod schedule_blend;
mod schedule_blend_plant;
mod schedule_blend_price;
mod schedule_blend_run;
mod schedule_blend_try;
mod schedule_steady;
mod schedule_case_compare;
mod schedule_case_made;
mod schedule_case_picks;
mod schedule_case_product;
mod schedule_case_ramps;
pub(crate) mod schedule_case_rows;
mod schedule_case_swaps;
mod schedule_cases;
mod schedule_costs;
mod colour_choices;
mod solid_colours;
mod solid_values;
mod schedule_haul_best;
mod schedule_dumps;
mod schedule_hauls;
mod schedule_trucks;
mod schedule_blend_view;
mod schedule_ground;
mod schedule_ground_view;
mod schedule_groups;
mod schedule_held;
mod schedule_named;
mod schedule_names;
mod schedule_dependency_pad;
mod schedule_name_page;
mod schedule_fields;
mod schedule_path_edits;
mod schedule_path_pad;
mod schedule_path_tasks;
mod schedule_paths;
mod schedule_ramps;
mod schedule_release;
mod schedule_report;
mod schedule_report_cases;
mod schedule_report_gantt;
mod schedule_report_rows;
mod schedule_results;
mod schedule_trace;
mod schedule_setup;
mod schedule_tree;
mod brief;
mod script_try;
mod measure;

pub use benches::{BENCH_FLOOR, BENCH_TOP, BENCHED_FROM, BenchEnd, BenchRule, CutByBenches, CutByBenchesParams, rule_for};
pub use blocks::{CutByPolygons, CutByPolygonsParams, CutBySeams, CutBySeamsParams, PolygonsFromLines, PolygonsFromLinesParams, check_cut_by_polygons, check_cut_by_seams, horizon_order};
pub use compare::{CompareSolids, CompareSolidsParams};
pub use build::{BuildOp, BuildStep, BuildStepParams, Rebuild, RebuildParams};
pub use deswik::{ImportDeswik, ImportDeswikParams, MeshesAs};
pub use exchange::{ExportCsv, ExportDxf, ExportParams, ExportSolids, ExportSolidsParams, ImportStrings, ImportStringsParams, LayerInFile};
pub use face::{ProjectDesign, ProjectDesignParams, ProjectStep, ProjectStepParams, SaveDesign, SaveDesignParams, Step, StepParams};
pub use grid::{ImportVulcanSeam, ImportVulcanSeamParams};
pub use interrogate::{COLUMN_DELTA, COLUMN_VOLUME, INTERROGATED, Interrogate, InterrogateParams, names_seam};
pub use layer::{CreateLayer, CreateLayerParams, DeleteLayer, DeleteLayerParams, RecolourLayer, RecolourLayerParams, RenameLayer, RenameLayerParams};
pub use ramp::{RampFromStart, RampFromStartParams};
pub use project::{ProjectString, ProjectStringParams, ProjectToParam};
pub use object::{CopyObjects, CopyParams, DeleteObject, DeleteObjects, MoveObjects, MoveObjectsParams, ObjectParams, ObjectsParams, RenameObject, RenameParams, TransformObjects, TransformParam, TransformParams};
pub use sheet::{SurfaceBetweenStrings, SurfaceBetweenStringsParams};
pub use seam::{BuildSeamModel, BuildSeamModelParams, ModelLinks, RelinkParams, RelinkSeamModels, SuggestSeamDefinition, SuggestSeamDefinitionParams, seam_links};
pub(crate) use solid::check_solids_made;
pub use spry::{ImportSpry, ImportSpryParams};
pub use solid::{CutBySurface, CutBySurfaceParams, ImportSolid, ImportSolidParams, ImportSolids, ImportSolidsParams, RepairSolids, RepairSolidsParams, SolidFromMesh};
pub use string::{
    CornerParam, CreateString, CreateStringParams, DeleteVertex, DeleteVertexParams, DeleteVertices, DeleteVerticesParams, DensifyString, DensifyStringParams, MoveVertices, MoveVerticesParams,
    VerticesAtCrossings, VerticesAtCrossingsParams, DrapeString, DrapeStringParams, FilletString, FilletStringParams, FilterString,
    FilterStringParams, InsertVertex, InsertVertexParams, JoinStrings, JoinStringsParams, MoveVertex, MoveVertexParams, NumberStrings,
    NumberStringsParams, OffsetString, OffsetStringParams, RedrawStretch, RedrawStretchParams, ReverseString, SetClosed, SetClosedParams, SetElevation, SetElevationParams, SetGrade, SetGradeParams, SideParam,
    SmoothString, SmoothStringParams, SplitString, SplitStringParams, StringParams, ExtendString, ExtendStringParams, TrimKeep, TrimString, TrimStringParams, ClipKeep, ClipString, ClipStringParams, PolygonBoolean, PolygonBooleanParams, PolygonOperation,
};
pub use strips::{JoinFaces, JoinFacesParams, SliceByFaces, SliceByFacesParams, SolidBetween, SolidBetweenParams, check_slice};
pub use surface::{ImportSurface, ImportSurfaceParams, MeshParams, SurfaceFromMesh};
pub use workflow::{SaveWorkflow, SaveWorkflowParams, WORKFLOW_LAYER};
pub use surface_compare::{CompareSurfaces, CompareSurfacesParams, THICKNESS_ROLE};
pub use surface_merge::{MergeKeep, MergeOutput, MergeSurfaces, MergeSurfacesParams};
pub use trim_in_plan::{TrimInPlan, TrimInPlanParams};
pub use surface_triangulate::{TriangulateStrings, TriangulateStringsParams};
pub use from_surfaces::{Contours, ContoursParams, FromSection, FromSectionParams, Outline, OutlineParams, WhereSurfacesMeet, WhereSurfacesMeetParams};
pub use measure::{MEASURES, Measure, MeasureParams, block_length, floor_dip, measure, plan_area};
pub use reserves_run::{
    ColumnSteps, FormulaTraceView, ParamRead, StepKind, TraceLineView, column_trace, formula_trace, OUT_OF_MODEL, RunReserves, RunReservesParams, STEPS, StepView, StepWrite, UNDERBURDEN_THICKNESS, UnitView, Working, dataflow_starter,
    reserves_preview, rerun_params, setup_of, table_column, StepUnits, units_at_step, ChangedSince, changed_since, Unsaved,
    Balance, CaseAtStep, ColumnDid, FlowGroup, FlowStep, SaidTotal, StepTime, StepTotals, Totals,
};
pub use read_by::{ColumnRead, ReadBy, Reader, read_by};
pub use setup_view::{BlocksView, FieldView, InputView, Named, SetupStep, SetupView, TableRead, setup_view};
pub use table_analyse::{AgainstParams, RemoveChart, RemoveChartParams, RemoveCheck, RemoveCheckParams, RemoveView, RemoveViewParams, SaveChart, SaveChartParams, SaveCheck, SaveCheckParams, SaveView, SaveViewParams};
pub use table_build::{AddField, AddFieldParams, AddStep, AddStepParams, MoveStep, MoveStepParams, NewTable, NewTableParams, BuildView, TableInputView, TableStepView, RemoveStep, RemoveStepParams, SetStep, SetStepParams, TableListed, check_steps, last_run, table_build_view, tables_list, interrogate_params, new_table_name, script_params};
pub use table_schema_text::{SCHEMA_TEXT_RULES, schema_brief, schema_from_text, schema_text};
pub use table_schema::{SchemaField, SchemaLevel, SchemaParams, SetTableSchema, apply_schema};
pub use table_inputs::{AddInput, AddInputParams, AddRows, AddRowsParams, InputAtParams, InputLevels, InputLevelsParams, LevelFill, NAME_COLUMN, NewInput, ReadSolids, ReadSolidsParams, RefreshInput, RemoveInput, SetCsvMapping, SetCsvMappingParams, fill_levels, merge_input_rows, solid_rows};
pub use table_setup::{SaveTableSetup, SaveTableSetupParams};
pub use table_take_in::{TakeHow, TakeIn, TakeInParams};
pub use moves::{MoveGroup, MovesUnder, TableBalance, column_under, table_balance, table_balance_under, table_moves, table_moves_under};
pub use zd_core::starter_steps::{REPLACED_BY_STARTER_STEPS, one_list_on_open, with_starter_steps};
pub use take_again::{SolidTable, TakeBlocksIn, TakeBlocksInParams, TakeInAgain, TakeInAgainParams, TakeInChanges, TakeItem, solid_table, take_in_changes, taken_from, tables_following_a_layer};
pub use case_state::{CaseHeadline, CaseState, DataflowState, case_headlines, case_state};
pub use row_dataflows::{RowAt, RowColumnAt, RowDataflowAtStep, RowFlow, RowStepInfo, RowsRan, row_dataflow_at_step, check_case, row_columns_of, row_flow, row_flows, row_flows_of, run_row_flow, run_row_steps};
pub use object_script::{ObjectScript, ObjectScriptParams};
pub use app_library::shipped_items;
pub use template_structure::{BlockRead, BlockReads};
pub use template::{FieldChoice, FieldMatch, TEMPLATES, TemplateAdded, TemplateHolds, TemplatePart, template_holds, templates_on};
pub use recipe::{CopyTable, CopyTableParams, LibraryAdd, LibraryAddParams, LibraryChanges, LibraryUpdate, LibraryUpdateParams, OwnRecipe, OwnRecipeParams, TableComparison, TotalDiff, AddPreview, KeyMap, OwnObject, library_add_preview, library_changes, library_save, map_keys, table_recipe, template_reads, read_library, table_compare, write_library};
pub use parameter_rows::{ParameterRows, parameter_rows, parameters_for_solid, range_of_solids, ranges_by_name, solid_in_words};
pub use parameters_split::{SplitPart, SplitSuggestion, split_suggestion};
pub use ranges::{DeleteRange, DeleteRangeParams, MakeRanges, MakeRangesParams, RangeView, RenameRange, RenameRangeParams, SaveRange, SaveRangeParams, has_old_filters, range_uses, ranges_changed_since, table_ranges};
pub use table_fields::{AddFractionSet, AddFractionSetParams, FieldSettings, SetTableFields, SetTableFieldsParams, SetTableLevels, SetTableLevelsParams};
pub use table_import::{ImportTable, ImportTableParams, table_of_csv};
pub use table_csv_mapping::{ChainLevel, ColumnGuess, ColumnSeen, CsvCheck, CsvPreview, FIRST_ROWS, Filled, TREE_SHOWN, TreeNode, csv_preview, csv_preview_for};
pub use schedule::{RunSchedule, RunScheduleParams, DUMPS_TABLE, SCHEDULE_ATTRIBUTE, SCHEDULE_TABLE_ATTRIBUTE, SCHEDULES_LAYER, TRUCKS_RAN_ATTRIBUTE};
pub(crate) use schedule::BLAST_LEAVES_ATTRIBUTE;
pub(crate) use schedule_fields::{report_fields, scenario_processes};
pub(crate) use schedule_results::{output_of, reporting_rows, run_edges, run_split};
pub(crate) use schedule_setup::ran_on;
pub use schedule_blend_price::WORTH_TABLE;
pub use schedule_blend::{BLEND_TABLES, BlendSchedule, BlendScheduleParams, BlendState, CAMPAIGNS_TABLE, RUN_TABLES, blend_table, blend_tables, schedule_blend_state};
pub use schedule_blend_plant::BlendPlant;
pub use schedule_case_picks::{CaseNumbers, CasePlace, ChangeSaid, schedule_case_numbers, schedule_case_places, schedule_changes_said};
pub use schedule_case_product::CaseProduct;
pub use schedule_case_ramps::{CASE_RAMPS_TABLE, RampFigures, RampOptionsView, RampProcess, RampRowView, RampStartView, RampSteepness, StripRampFigures, schedule_ramp_options};
pub use schedule_case_rows::CaseChange;
pub use schedule_case_swaps::{CaseSwap, schedule_case_swaps};
pub use schedule_case_compare::{CaseDifference, CaseStep, CasesCompared, schedule_compare_cases};
pub use schedule_case_made::{MakeCaseScenario, MakeCaseScenarioParams, schedule_case_played};
pub use schedule_cases::{CASE_MONTHS_TABLE, CASE_RUNS_TABLE, CaseFigures, CaseKind, CaseMeasure, CaseMeasures, CaseRun, CaseRunView, CaseSeries, CaseView, LeverView, OwnMeasure, RunCases, RunCasesParams, ScheduleCasesView, schedule_case_output, schedule_cases, schedule_try_changes};
pub use schedule_steady::{FleetTriesView, FleetTryView, SteadyTrucks, SteadyTry, SteadyWithin, schedule_steady_trucks, schedule_try_fleet};
pub use schedule_hauls::{HaulLegView, HaulPeriodsView, HaulRouteView, HaulsPageView, HaulsRunView, RoadView, schedule_haul_route, schedule_hauls_page};
pub use schedule_haul_best::{HaulMoveView, HaulsBestView, HaulsSharedView, schedule_hauls_best};
pub use schedule_costs::{CostDumpView, CostLineView, CostPeriodsView, CostRowView, CostsPageView, CostsRunView, schedule_costs_page};
pub use schedule_dumps::{DumpBlocksView, DumpChoiceView, DumpChoicesView, DumpPeriodsView, DumpRiseView, DumpsPageView, DumpsRunView, DumpReleaseView, TipLineView, UnsentView, schedule_dump_choices, schedule_dump_rise, schedule_dumps_page};
pub use schedule_trucks::{FleetTotal, LoadingView, NoLimitView, NoTimeView, RowFitsView, TrucksPageView, TrucksRunTotal, TrucksTotal, schedule_no_limit, schedule_trucks_page, schedule_trucks_total};
pub use schedule_blend_try::{BlendTries, BlendTry, MOST_TRIED, schedule_try_prices};
pub use schedule_blend_view::{BlendAtPlant, BlendBalance, BlendBeside, BlendCampaign, BlendCoal, BlendCoalAtPlant, BlendCoalPlanned, BlendFraction, BlendLot, BlendMade, BlendMet, BlendPeriod, BlendPile, BlendPlanned, BlendPrice, BlendProduct, BlendQuality, BlendRun, BlendSpec, BlendView, BlendWashing, BlendWay, schedule_blend_fractions, schedule_blend_view};
pub use colour_choices::{ColourChoice, ColourChoiceGroup, ColourChoices, colour_choices};
pub use solid_colours::{LegendChart, LegendKind, LegendRow, LegendView, NamesAsked, Settled, SolidColours, colours_of_look, name_colours, solid_colours, solids_on_hidden_rows};
pub use solid_values::{NONE as NO_WORD, SolidValues, Values, solid_values};
pub use schedule_groups::{GroupingView, PlanStringView, PutInGroup, PutInGroupParams, ScheduleGroupsView, leaf_values_by_solid, schedule_groups};
pub use schedule_dependency_pad::{LoopView, SetDependencies, SetDependenciesParams, schedule_loop, schedule_places};
pub use schedule_fields::ReportFieldView;
pub(crate) use schedule_held::heights_of;
pub use schedule_held::SetupCache;
pub use schedule_path_edits::{CopyPath, CopyPathParams, PathLineBlocks, PathLineBlocksParams, SavePathRange, SavePathRangeParams, SetPath, SetPathParams, SplitPathLine, SplitPathLineParams};
pub use schedule_path_pad::{LineFieldView, LineFieldsView, PathWordsView, schedule_line_fields, schedule_path_words};
pub use schedule_path_tasks::{RunChange, PathRunView, PathTaskView, PathTasksView, SortedBy, TaskDugView, TriedOrder, schedule_path_tasks, schedule_split};
pub use schedule_paths::{AddToPath, AddToPathParams, PathLineView, PathProcessView, PathUnitView, PathMapView, PathOrderView, PathsFromRates, PathsFromRatesParams, PathsView, paths_older, schedule_path_map, schedule_path_order, schedule_paths};
pub use schedule_ground_view::{GroundView, OutlinePeriodView, OutlinesView, schedule_dug_hours, schedule_ground_view, schedule_outlines_view};
pub use schedule_ground::{EveryPeriod, GroundOutput, PeriodPolygons, PeriodPolygonsParams, SurfaceAt, SurfaceAtParams};
pub use schedule_release::{ReleaseLineView, ReleaseView, ReleaseWaitView, ReleaseWhyView, schedule_release, schedule_release_why};
pub(crate) use schedule_report::{COAL, COST_TOTAL, hex, picture_kind, PRODUCT, ReportTasks, WAITED, WASTE, pits_by, schedule_report_tasks, scheduled_levels};
pub use schedule_report::{Headline, LeftOut, PictureLook, PictureTaken, PicturesTaken, ReportAsk, ReportCheck, ReportColours, ReportRead, ReportRow, ReportSheet, RowMade, RowsOf, RunState, ScheduleReportView, SheetOf, schedule_ran_at, schedule_report, schedule_report_days, schedule_reports, schedule_run_state};
pub use schedule_report_cases::{ReportCase, ReportCases};
pub use schedule_report_gantt::{GanttBar, GanttUnit, PictureAt, ReportGantt};
pub use schedule_report_rows::{ReportRows, ReportSection};
pub use schedule_results::{PeriodsView, ProcessDoneView, ScheduleResultsView, SolidLeavesView, TaskWordsView, TasksView, UnitDoneView, schedule_measures, schedule_results, schedule_solid_leaves, schedule_task, solid_leaves_of};
pub use schedule_named::{FieldSeries, NamedPartView, NamedPeriodsView, NamedScenarioView, PART_JOIN, PART_WORDS, PeriodSeries, named_periods, named_scenario, named_scenarios, part_key, part_named, scenario_named, scenario_table_names};
pub use schedule_name_page::{NameColumnView, NamePlace, NameStacksView, NamesOnPitView, SetNames, SetNamesParams, SharedNameView, StackLevelView, StackWordView, StretchView, SuggestedView, schedule_name_stacks, schedule_names_on_pit};
pub use schedule_names::{
    DeleteGrouping, DeleteGroupingParams, DeleteName, DeleteNameParams, DeleteSet, DeleteSetParams, DeleteSort, DeleteSortParams, NameUsesView, SaveGrouping, SaveGroupingParams, SaveName, SaveNameParams, SaveSet, SaveSetParams, SaveSort,
    SaveSortParams, schedule_name_uses,
};
pub use schedule_tree::{ScheduleTreeView, TreeInput, TreePart, TreeScenario, schedule_tree};
pub use schedule_ramps::{DugIn, RampGroundView, StripRampView, WayOutView, schedule_ramp_ground, schedule_way_out};
pub use schedule_setup::{BringUpResults, BringUpResultsParams, results_older, CapacityView, CheckLineView, CopySchedule, CopyScheduleParams, MakePart, MakePartParams, NewSchedule, NewScheduleParams, OwnParts, OwnPartsParams, SETUP_PARTS, ScheduleSetupView, ScheduledField, ScheduledView, SetRows, SetRowsParams, SetSchedule, SetScheduleParams, SetupColumnView, SetupPartView, SetupTableView, DiggerView, ParamColumnView, ParamTableView, RampLineView, ReachView, ResultTableView, RuleLinksView, UnitHoursView, PlainReader, PlainTableView, owns_too_little, plain_table, rows_written, schedule_diggers, schedule_number, schedule_reach, schedule_rule_reach, schedule_setup, schedule_setup_logged, schedule_table_state};
pub use schedule_trace::{LeafProcessView, LeafTraceView, PeriodLeafView, PeriodTraceView, TraceCheckView, TraceSolidView, TraceCache, TraceTaskView, schedule_leaf_trace, schedule_period_trace};
pub use brief::{BriefAsk, BriefFor, ScriptKind, brief};
pub use script_try::{Tried, check_script, try_script};
pub use plant::PlantStep;
pub use plant_made::{Fed, PerfectCut, PlantDensities, PlantDensitiesParams, PlantMade, PlantOn, SetAt, plant_made, plants_on};
pub use washability::{CARRY_STEP as WASHABILITY_CARRY_STEP, WashCut, WashGrids};
pub use waste_allocation::{ADD_ON as WASTE_ALLOCATION_ADD_ON, PROCESSES as WASTE_PROCESSES, schedule_fields as waste_schedule_fields, tables as waste_allocation_tables, waste_allocation_add_on};
pub(crate) use starter::plain_name;
pub use starter::{DISCARDED, RENAMED_FIELDS, TONNES_AD_PER_M3, renamed_from_older, starter_formulas, with_starter_formulas};
pub use zd_script::REFERENCE as FORMULA_REFERENCE;
pub use formulas::{FormulaNames, FormulaProblem, FormulaReport, FormulaTestResult, check_formula, check_formula_with, check_row_formula, FORMULA_STAGES, LABELS as FORMULA_LABELS, check_allocation_steps, check_formula_steps, check_formula_steps_flagging, declare_words, declared as formula_declared};
pub use dataflow::{DATAFLOW_LAYER, ExportParameters, PARAMETERS_LAYER, SaveDataflow, SaveParameters};
pub use scripts::{NamedTables, SCRIPTS_LAYER, SaveScript, SaveScriptParams, bind_loads, bind_lookups, check_curves, curve_readers, libraries_of, lookups_by_id};
pub use table_script::{GridWork, RunTableScript, ScriptInto, TABLES_LAYER, TableScriptParams, check_table_script, check_table_steps, compile_table_script};
pub use zd_script::{Libraries as ScriptLibraries, check_library, help as script_help};
pub use attributes::{AttributeCell, CalculateInTable, CalculateParams, EnterInTable, EnterParams, Entry, RemoveColumn, RemoveColumnParams, SetAttributes, SetAttributesParams, TableCell};
pub use update_records::{RecordChange, RecordsMode, RecordsReport, RecordsTarget, RemoveRows, UpdateRecords, UpdateRecordsParams, match_records};

use crate::{CommandError, Module, Registry};

pub fn register_all(registry: &mut Registry) {
    // Each command in the module a licence turns on to run it (decision 0098).
    // Viewer (free): open, show, measure, interrogate, compare, import and export; nothing designed or cut.
    registry.register(Module::Viewer, CreateLayer);
    registry.register(Module::Viewer, ExportParameters);
    registry.register(Module::Viewer, Measure);
    registry.register(Module::Viewer, RenameLayer);
    registry.register(Module::Viewer, RecolourLayer);
    registry.register(Module::Viewer, CompareSurfaces);
    registry.register(Module::Viewer, ImportStrings);
    registry.register(Module::Viewer, ImportSurface);
    registry.register(Module::Viewer, ImportSolid);
    registry.register(Module::Viewer, ImportSolids);
    registry.register(Module::Viewer, ImportDeswik);
    registry.register(Module::Viewer, ImportSpry);
    registry.register(Module::Viewer, Interrogate);
    registry.register(Module::Viewer, CompareSolids);
    registry.register(Module::Viewer, ImportVulcanSeam);
    registry.register(Module::Viewer, ExportDxf);
    registry.register(Module::Viewer, ExportCsv);
    registry.register(Module::Viewer, ExportSolids);
    // Design: strings, faces, ramps, surfaces, workflows and editing objects.
    registry.register(Module::Design, DeleteLayer);
    registry.register(Module::Design, DeleteObjects);
    registry.register(Module::Design, MoveObjects);
    registry.register(Module::Design, TransformObjects);
    registry.register(Module::Design, CopyObjects);
    registry.register(Module::Design, RenameObject);
    registry.register(Module::Design, SetAttributes);
    registry.register(Module::Design, DeleteObject);
    registry.register(Module::Design, CreateString);
    registry.register(Module::Design, WhereSurfacesMeet);
    registry.register(Module::Design, MergeSurfaces);
    registry.register(Module::Design, TrimInPlan);
    registry.register(Module::Design, TriangulateStrings);
    registry.register(Module::Design, Contours);
    registry.register(Module::Design, Outline);
    registry.register(Module::Design, FromSection);
    registry.register(Module::Design, InsertVertex);
    registry.register(Module::Design, MoveVertex);
    registry.register(Module::Design, DeleteVertex);
    registry.register(Module::Design, MoveVertices);
    registry.register(Module::Design, DeleteVertices);
    registry.register(Module::Design, VerticesAtCrossings);
    registry.register(Module::Design, DensifyString);
    registry.register(Module::Design, RedrawStretch);
    registry.register(Module::Design, SetGrade);
    registry.register(Module::Design, OffsetString);
    registry.register(Module::Design, NumberStrings);
    registry.register(Module::Design, PolygonsFromLines);
    registry.register(Module::Design, DrapeString);
    registry.register(Module::Design, SetElevation);
    registry.register(Module::Design, ReverseString);
    registry.register(Module::Design, SetClosed);
    registry.register(Module::Design, SplitString);
    registry.register(Module::Design, JoinStrings);
    registry.register(Module::Design, TrimString);
    registry.register(Module::Design, ExtendString);
    registry.register(Module::Design, ClipString);
    registry.register(Module::Design, PolygonBoolean);
    registry.register(Module::Design, SmoothString);
    registry.register(Module::Design, FilletString);
    registry.register(Module::Design, FilterString);
    registry.register(Module::Design, ProjectString);
    registry.register(Module::Design, SurfaceBetweenStrings);
    registry.register(Module::Design, RampFromStart);
    registry.register(Module::Design, SurfaceFromMesh);
    registry.register(Module::Design, ProjectStep);
    registry.register(Module::Design, SaveDesign);
    registry.register(Module::Design, ProjectDesign);
    registry.register(Module::Design, Step);
    registry.register(Module::Design, BuildStep);
    registry.register(Module::Design, Rebuild);
    registry.register(Module::Design, JoinFaces);
    registry.register(Module::Design, SaveWorkflow);
    // Solids and blocks: solids, cuts, blocks, benches and seam models.
    registry.register(Module::Solids, CutByPolygons);
    registry.register(Module::Solids, CutBySeams);
    registry.register(Module::Solids, CutByBenches);
    registry.register(Module::Solids, SolidFromMesh);
    registry.register(Module::Solids, RepairSolids);
    registry.register(Module::Solids, CutBySurface);
    registry.register(Module::Solids, SliceByFaces);
    registry.register(Module::Solids, SolidBetween);
    registry.register(Module::Solids, SuggestSeamDefinition);
    registry.register(Module::Solids, BuildSeamModel);
    registry.register(Module::Solids, RelinkSeamModels);
    // Reserves: parameters, dataflows and their formulas, reserves runs.
    registry.register(Module::Reserves, SaveParameters);
    registry.register(Module::Reserves, parameters_split::SplitParameters);
    registry.register(Module::Reserves, SaveTableSetup);
    registry.register(Module::Reserves, NewTable);
    registry.register(Module::Reserves, AddField);
    registry.register(Module::Reserves, AddStep);
    registry.register(Module::Reserves, SetStep);
    registry.register(Module::Reserves, MoveStep);
    registry.register(Module::Reserves, RemoveStep);
    registry.register(Module::Reserves, PlantDensities);
    registry.register(Module::Reserves, AddInput);
    registry.register(Module::Reserves, AddRows);
    registry.register(Module::Reserves, RefreshInput);
    registry.register(Module::Reserves, RemoveInput);
    registry.register(Module::Reserves, InputLevels);
    registry.register(Module::Reserves, SetCsvMapping);
    registry.register(Module::Reserves, SetTableSchema);
    registry.register(Module::Reserves, ReadSolids);
    registry.register(Module::Reserves, SetTableLevels);
    registry.register(Module::Reserves, SetTableFields);
    registry.register(Module::Reserves, AddFractionSet);
    registry.register(Module::Reserves, OwnRecipe);
    registry.register(Module::Reserves, SaveRange);
    registry.register(Module::Reserves, RenameRange);
    registry.register(Module::Reserves, DeleteRange);
    registry.register(Module::Reserves, MakeRanges);
    registry.register(Module::Reserves, SaveView);
    registry.register(Module::Reserves, RemoveView);
    registry.register(Module::Reserves, SaveChart);
    registry.register(Module::Reserves, RemoveChart);
    registry.register(Module::Reserves, SaveCheck);
    registry.register(Module::Reserves, RemoveCheck);
    registry.register(Module::Reserves, LibraryAdd);
    registry.register(Module::Reserves, LibraryUpdate);
    registry.register(Module::Reserves, CopyTable);
    registry.register(Module::Reserves, TakeIn);
    registry.register(Module::Reserves, TakeInAgain);
    registry.register(Module::Reserves, TakeBlocksIn);
    registry.register(Module::Reserves, ObjectScript);
    registry.register(Module::Reserves, ImportTable);
    registry.register(Module::Reserves, SaveDataflow);
    registry.register(Module::Reserves, RunReserves);
    registry.register(Module::Reserves, EnterInTable);
    registry.register(Module::Reserves, RemoveColumn);
    registry.register(Module::Reserves, UpdateRecords);
    registry.register(Module::Reserves, CalculateInTable);
    registry.register(Module::Reserves, SaveScript);
    registry.register(Module::Reserves, RunTableScript);
    // The scheduler (0100): under Reserves until its own licence module, `schedule`, comes with the app side.
    registry.register(Module::Reserves, RunSchedule);
    registry.register(Module::Reserves, BlendSchedule);
    registry.register(Module::Reserves, RunCases);
    registry.register(Module::Reserves, SurfaceAt);
    registry.register(Module::Reserves, PeriodPolygons);
    registry.register(Module::Reserves, NewSchedule);
    registry.register(Module::Reserves, CopySchedule);
    registry.register(Module::Reserves, MakeCaseScenario);
    registry.register(Module::Reserves, SetSchedule);
    registry.register(Module::Reserves, MakePart);
    registry.register(Module::Reserves, OwnParts);
    registry.register(Module::Reserves, BringUpResults);
    registry.register(Module::Reserves, PutInGroup);
    registry.register(Module::Reserves, PathsFromRates);
    registry.register(Module::Reserves, AddToPath);
    registry.register(Module::Reserves, PathLineBlocks);
    registry.register(Module::Reserves, SplitPathLine);
    registry.register(Module::Reserves, CopyPath);
    registry.register(Module::Reserves, SavePathRange);
    registry.register(Module::Reserves, SetPath);
    registry.register(Module::Reserves, SaveSort);
    registry.register(Module::Reserves, DeleteSort);
    registry.register(Module::Reserves, SaveGrouping);
    registry.register(Module::Reserves, SaveSet);
    registry.register(Module::Reserves, SetDependencies);
    registry.register(Module::Reserves, DeleteSet);
    registry.register(Module::Reserves, SaveName);
    registry.register(Module::Reserves, SetNames);
    registry.register(Module::Reserves, DeleteName);
    registry.register(Module::Reserves, DeleteGrouping);
    registry.register(Module::Reserves, SetRows);
}

fn finite(point: &[f64; 3]) -> Result<(), CommandError> {
    if point.iter().all(|c| c.is_finite()) {
        Ok(())
    } else {
        Err(CommandError::Invalid(format!("point {point:?} is not finite")))
    }
}

/// Runs `work` on every item across the machine's cores; results come back in item order.
/// [`in_parallel`] for a long run (decision 0060): says how many of the items are done as each finishes, and once the
/// run is cancelled takes no more and refuses it, so nothing is applied.
pub(crate) fn in_parallel_watched<I: Sync, T: Send>(inputs: &crate::Inputs<'_>, of: &'static str, items: &[I], work: impl Fn(&I) -> T + Sync) -> Result<Vec<T>, crate::CommandError> {
    inputs.progress(0, items.len(), of);
    let done = in_parallel(items, |item| {
        inputs.stop_if_cancelled().ok()?;
        let result = work(item);
        inputs.step();
        Some(result)
    });
    inputs.stop_if_cancelled()?;
    Ok(done.into_iter().map(|r| r.expect("not cancelled, so every item ran")).collect())
}

pub(crate) fn in_parallel<I: Sync, T: Send>(items: &[I], work: impl Fn(&I) -> T + Sync) -> Vec<T> {
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get()).clamp(1, items.len().max(1));
    // Each core takes the next item not yet taken, so a run of heavy items isn't left to one core while the others
    // stand idle; the results go back in the items' order.
    let next = std::sync::atomic::AtomicUsize::new(0);
    let mut done: Vec<(usize, T)> = std::thread::scope(|scope| {
        let (work, next) = (&work, &next);
        let handles: Vec<_> = (0..threads)
            .map(|_| {
                scope.spawn(move || {
                    let mut mine = Vec::new();
                    loop {
                        let k = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        let Some(item) = items.get(k) else { break };
                        mine.push((k, work(item)));
                    }
                    mine
                })
            })
            .collect();
        handles.into_iter().flat_map(|h| h.join().expect("worker thread")).collect()
    });
    done.sort_unstable_by_key(|(k, _)| *k);
    done.into_iter().map(|(_, result)| result).collect()
}
