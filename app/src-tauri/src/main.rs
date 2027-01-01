// Hides the console window in release builds on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod changes;
mod commands;
mod licence;
mod render;
mod section;
mod selection;
mod shared;
mod state;
mod synthetic;

use tauri::{Emitter, Manager, RunEvent, WindowEvent};

fn main() {
    // The licence is read before anything runs (decision 0098): without one, the app is the Viewer.
    licence::check();
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(state::AppState::default())
        .invoke_handler(tauri::generate_handler![
            commands::project_summary,
            commands::object_details,
            commands::names_since,
            commands::run_command,
            commands::table_model,
            commands::table_schema_check,
            commands::table_schema_text,
            commands::table_schema_from_text,
            commands::level_positions,
            commands::library_items,
            commands::library_add_preview,
            commands::template_reads,
            commands::library_save,
            commands::template_holds,
            commands::library_changes,
            commands::table_compare,
            commands::table_recipe,
            commands::table_ranges,
            commands::take_in_changes,
            commands::solid_table,
            commands::run_workflow,
            commands::add_waste_allocation,
            commands::add_washability,
            commands::add_plant,
            commands::table_plants,
            commands::plant_made,
            commands::parameters_read_by,
            commands::table_setup_view,
            commands::objects_calculated,
            commands::script_brief,
            commands::brief_check,
            commands::run_all_cases,
            commands::capture_workflow,
            commands::add_workflow_step,
            commands::write_workflow_report,
            commands::workflow_reports,
            commands::write_table_report,
            commands::table_reports,
            commands::open_report,
            commands::run_progress,
            commands::cancel_run,
            commands::undo,
            commands::redo,
            commands::undo_mark,
            commands::join_runs,
            commands::new_project,
            commands::open_project,
            commands::project_there,
            commands::save_project,
            commands::check_links,
            commands::set_layer_visible,
            commands::show_side,
            commands::schedule_table_state,
            commands::plain_table,
            commands::set_layer_filter,
            commands::set_reserves_filter,
            commands::field_sets,
            commands::set_field_sets,
            commands::table_tabs,
            commands::set_table_tabs,
            commands::reserves_filter_rows,
            commands::layer_attributes,
            commands::workflow_input_rows,
            commands::set_objects_visible,
            commands::set_looks,
            commands::set_layer_opacity,
            commands::set_contours,
            commands::run_log,
            commands::objects_attributes,
            commands::solids_table,
            commands::table_grid,
            commands::table_measures,
            commands::table_chart,
            commands::table_pivot,
            commands::table_chart_rows,
            commands::table_checks,
            commands::table_schedule_ready,
            commands::table_check_rows,
            commands::table_analyse,
            commands::reserves_changed,
            commands::records_preview,
            commands::table_csv_preview,
            commands::calc_check,
            commands::calc_trace,
            commands::calc_parameters,
            commands::scenarios_to_read,
            commands::script_check,
            commands::reserves_step_grid,
            commands::reserves_case_step,
            commands::case_state,
            commands::schedule_setup,
            commands::schedule_tree,
            commands::schedule_groups,
            commands::schedule_leaf_values,
            commands::schedule_results,
            commands::schedule_blend,
            commands::schedule_blend_fractions,
            commands::schedule_try_prices,
            commands::schedule_dumps_page,
            commands::schedule_dump_choices,
            commands::schedule_hauls_page,
            commands::schedule_hauls_best,
            commands::schedule_costs_page,
            commands::schedule_haul_route,
            commands::schedule_trucks_page,
            commands::schedule_no_limit,
            commands::schedule_steady_trucks,
            commands::schedule_report_list,
            commands::schedule_report_days,
            commands::schedule_report_page,
            commands::schedule_report_sheets,
            commands::make_schedule_report,
            commands::schedule_report_files,
            commands::schedule_measures,
            commands::schedule_cases,
            commands::schedule_compare_cases,
            commands::schedule_case_numbers,
            commands::schedule_case_places,
            commands::schedule_ramp_options,
            commands::schedule_run_state,
            commands::schedule_case_swaps,
            commands::schedule_changes_said,
            commands::schedule_try_fleet,
            commands::schedule_trucks_total,
            commands::write_csv,
            commands::schedule_task,
            commands::schedule_solid_leaves,
            commands::schedule_starting_surface,
            commands::schedule_ground,
            commands::schedule_outlines,
            commands::play_dug,
            commands::schedule_dump_rise,
            commands::play_over,
            commands::schedule_reach,
            commands::schedule_number,
            commands::schedule_paths,
            commands::schedule_path_map,
            commands::schedule_release,
            commands::schedule_release_why,
            commands::schedule_ramp_ground,
            commands::schedule_way_out,
            commands::schedule_path_order,
            commands::schedule_loop,
            commands::schedule_name_stacks,
            commands::schedule_names_on_pit,
            commands::schedule_places,
            commands::schedule_path_words,
            commands::schedule_line_fields,
            commands::schedule_path_tasks,
            commands::schedule_split,
            commands::schedule_name_uses,
            commands::schedule_period_trace,
            commands::schedule_pick,
            commands::case_headlines,
            commands::tables_list,
            commands::table_run_steps,
            commands::table_build_view,
            commands::dataflow_starter,
            commands::row_dataflow_step,
            commands::reserves_tree,
            commands::reserves_breakdown,
            commands::reserves_solids,
            commands::table_moves,
            commands::table_balance,
            commands::reserves_column,
            commands::reserves_column_trace,
            commands::reserves_rerun_params,
            commands::parameters_picked,
            commands::parameters_rows,
            commands::parameters_range_of,
            commands::parameters_split_suggestion,
            commands::parameters_check,
            commands::dataflow_check,
            commands::formula_check,
            commands::formula_trace,
            commands::formula_reference,
            commands::script_help,
            commands::reserves_node_of,
            commands::deswik_layers,
            commands::spry_contents,
            commands::stage_object,
            commands::stage_levels,
            commands::stage_layer_levels,
            commands::stage_layer_solids,
            commands::objects_bounds,
            commands::solids_under,
            commands::solid_volumes,
            commands::check_slice,
            commands::check_cut_by_polygons,
            commands::check_cut_by_seams,
            commands::objects_in_box,
            commands::section_lines,
            commands::stage_seam_horizon,
            commands::solid_colours,
            commands::look_colours,
            commands::colour_choices,
            commands::name_colours,
            commands::set_colouring,
            commands::set_legend,
            commands::set_hidden_rows,
            commands::set_colour_looks,
            commands::show_colour_look,
            commands::prepare_synthetic,
            commands::fetch_mesh_shared,
            commands::fetch_mesh_ipc,
            commands::build_snap_index,
            commands::snap_ray,
            commands::snap_rays,
            commands::section_snap,
            commands::section_pick,
            commands::bench_config,
            commands::write_results,
            commands::write_picture,
            commands::project_unsaved,
            commands::exit_app,
            licence::licence_status,
            licence::load_licence,
            licence::command_modules,
        ])
        .setup(|app| {
            // The main window, made here rather than from the config so it can open a window of its own: the Tables
            // side popped out (decision 0109). The config holds its size and title, with `create` off.
            let config = app.config().app.windows.iter().find(|w| w.label == "main").cloned().expect("the main window's config");
            let handle = app.handle().clone();
            let popped = std::sync::atomic::AtomicUsize::new(0);
            tauri::WebviewWindowBuilder::from_config(app.handle(), &config)?
                .on_new_window(move |_url, features| {
                    // A window of the app's own, so the page it opens is served as the main window's is.
                    let n = popped.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let made = tauri::WebviewWindowBuilder::new(&handle, format!("popout-{n}"), tauri::WebviewUrl::External("about:blank".parse().expect("a URL")))
                        .window_features(features)
                        .title("Zovlyn Pit Design: Tables")
                        .build();
                    match made {
                        Ok(window) => tauri::webview::NewWindowResponse::Create { window },
                        Err(_) => tauri::webview::NewWindowResponse::Deny,
                    }
                })
                .build()?;
            Ok(())
        })
        .on_window_event(|window, event| {
            // Closing with work unsaved, or a run going, asks first (app review brief, 17 Nov, item 1): the window
            // stays and the app is told to ask Save, Don't save or Cancel. Nothing to lose closes at once.
            if let WindowEvent::CloseRequested { api, .. } = event
                && window.label() == "main"
                && window.state::<state::AppState>().app.lock().would_lose_work()
            {
                api.prevent_close();
                let _ = window.emit("close-asked", ());
            }
        })
        .build(tauri::generate_context!())
        .expect("error while building Zovlyn Pit Design")
        .run(|handle, event| {
            // However the app closes, the project file is let go of, so its lock note doesn't outlive the window.
            if let RunEvent::Exit = event {
                handle.state::<state::AppState>().app.lock().closing();
            }
        });
}
