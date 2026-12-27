@echo off
rem Fast content gate: archive/data/text/pool checks. No network, no builds.
setlocal
cd /d "%~dp0.."
python scripts\build_content.py --check || exit /b 1
python scripts\build_classes_v2.py --check || exit /b 1
python scripts\build_classic_v3.py --check || exit /b 1
python scripts\build_classic_v4.py --check || exit /b 1
python scripts\build_classic_v5.py --check || exit /b 1
python scripts\build_classic_v6.py --check || exit /b 1
python scripts\build_classic_v7.py --check || exit /b 1
python scripts\build_classic_v8.py --check || exit /b 1
python scripts\build_classic_v9.py --check || exit /b 1
python scripts\build_classic_v10.py --check || exit /b 1
python scripts\build_classic_v11.py --check || exit /b 1
python scripts\build_classic_v12.py --check || exit /b 1
python scripts\build_classic_v13.py --check || exit /b 1
python scripts\build_classic_v14.py --check || exit /b 1
python scripts\build_classic_v15.py --check || exit /b 1
python scripts\build_classic_v16.py --check || exit /b 1
python scripts\build_classic_v17.py --check || exit /b 1
python scripts\build_classic_v18.py --check || exit /b 1
python scripts\build_classic_v19.py --check || exit /b 1
python scripts\build_classic_v20.py --check || exit /b 1
python scripts\build_classic_v21.py --check || exit /b 1
python scripts\build_classic_v22.py --check || exit /b 1
python scripts\build_classic_v23.py --check || exit /b 1
python scripts\build_classic_v24.py --check || exit /b 1
python scripts\build_classic_v25.py --check || exit /b 1
python scripts\build_classic_v26.py --check || exit /b 1
python scripts\build_classic_v27.py --check || exit /b 1
python scripts\build_classic_v28.py --check || exit /b 1
python scripts\build_classic_v29.py --check || exit /b 1
python scripts\build_classic_v30.py --check || exit /b 1
python scripts\build_classic_v31.py --check || exit /b 1
python scripts\build_classic_v32.py --check || exit /b 1
python scripts\build_classic_v33.py --check || exit /b 1
python scripts\build_classic_v34.py --check || exit /b 1
python scripts/build_classic_v35.py --check || exit /b 1
python scripts/build_classic_v36.py --check || exit /b 1
python scripts/build_classic_v37.py --check || exit /b 1
python scripts/build_classic_v38.py --check || exit /b 1
python scripts/build_classic_v39.py --check || exit /b 1
python scripts/build_classic_v40.py --check || exit /b 1
python scripts/build_classic_v41.py --check || exit /b 1
python scripts/build_classic_v42.py --check || exit /b 1
python scripts/build_classic_v43.py --check || exit /b 1
python scripts\build_gvg_shredder_v2.py --check || exit /b 1
python scripts\card_audit.py --output docs\CARD_AUDIT.md || exit /b 1
python scripts\rule_audit.py || exit /b 1
python scripts\check_classes_sources.py || exit /b 1
python scripts\coverage_matrix.py --output docs\COVERAGE.md || exit /b 1
echo content gates passed
