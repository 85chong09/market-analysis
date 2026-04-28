import json
import os
from pathlib import Path
from collections import defaultdict
from datetime import datetime

DOWNLOAD_DIR = Path(r"d:\market-analysis\downloaded_data")

def validate_downloaded_data():
    """验证下载的数据并生成报告"""
    
    print("=" * 80)
    print("数据验证报告")
    print("=" * 80)
    
    if not DOWNLOAD_DIR.exists():
        print(f"错误: 下载目录不存在: {DOWNLOAD_DIR}")
        return None
    
    summary_path = DOWNLOAD_DIR / "download_summary.json"
    if not summary_path.exists():
        print(f"错误: 下载摘要文件不存在: {summary_path}")
        return None
    
    with open(summary_path, 'r', encoding='utf-8') as f:
        summary = json.load(f)
    
    print(f"\n下载时间: {summary.get('download_time', 'N/A')}")
    print(f"总成功数: {summary.get('total_success', 0)}")
    print(f"总失败数: {summary.get('total_failed', 0)}")
    
    results = summary.get('results', [])
    
    total_records = 0
    symbol_stats = defaultdict(dict)
    all_intervals = set()
    
    for result in results:
        symbol = result.get('symbol', 'N/A')
        name = result.get('name', 'N/A')
        type_ = result.get('type', 'N/A')
        intervals = result.get('intervals', {})
        
        symbol_stats[symbol] = {
            'name': name,
            'type': type_,
            'intervals': {}
        }
        
        for interval, data in intervals.items():
            all_intervals.add(interval)
            success = data.get('success', False)
            count = data.get('count', 0)
            datasource = data.get('datasource', 'N/A')
            
            symbol_stats[symbol]['intervals'][interval] = {
                'success': success,
                'count': count,
                'datasource': datasource
            }
            
            if success:
                total_records += count
    
    print("\n" + "=" * 80)
    print("按标的统计")
    print("=" * 80)
    
    for symbol, stats in symbol_stats.items():
        print(f"\n【{symbol}】 {stats['name']} ({stats['type']})")
        print("-" * 40)
        
        for interval in sorted(all_intervals):
            interval_data = stats['intervals'].get(interval, {})
            success = interval_data.get('success', False)
            count = interval_data.get('count', 0)
            datasource = interval_data.get('datasource', 'N/A')
            
            status = "✓" if success else "✗"
            count_str = f"{count}条" if success else "失败"
            
            print(f"  {status} {interval:5s}: {count_str:8s} (数据源: {datasource})")
    
    print("\n" + "=" * 80)
    print("数据文件验证")
    print("=" * 80)
    
    json_files = list(DOWNLOAD_DIR.glob("*_*.json"))
    json_files = [f for f in json_files if f.name != "download_summary.json"]
    
    valid_files = 0
    invalid_files = 0
    
    for file_path in sorted(json_files):
        try:
            with open(file_path, 'r', encoding='utf-8') as f:
                data = json.load(f)
            
            symbol = data.get('symbol', 'N/A')
            interval = data.get('interval', 'N/A')
            count = data.get('count', 0)
            datasource = data.get('datasource', 'N/A')
            data_list = data.get('data', [])
            
            if len(data_list) == count:
                print(f"  ✓ {file_path.name}: {symbol} {interval} - {count}条记录 (数据源: {datasource})")
                valid_files += 1
            else:
                print(f"  ✗ {file_path.name}: 记录数不匹配 (count={count}, actual={len(data_list)})")
                invalid_files += 1
                
        except Exception as e:
            print(f"  ✗ {file_path.name}: 读取错误 - {e}")
            invalid_files += 1
    
    print("\n" + "=" * 80)
    print("汇总统计")
    print("=" * 80)
    print(f"  标的数量: {len(symbol_stats)}")
    print(f"  周期类型: {len(all_intervals)}")
    print(f"  有效JSON文件: {valid_files}")
    print(f"  无效JSON文件: {invalid_files}")
    print(f"  总记录数: {total_records}")
    
    print("\n" + "=" * 80)
    print("数据采样预览 (前5条)")
    print("=" * 80)
    
    if json_files:
        sample_file = json_files[0]
        with open(sample_file, 'r', encoding='utf-8') as f:
            sample_data = json.load(f)
        
        print(f"\n采样文件: {sample_file.name}")
        print(f"标的: {sample_data.get('symbol')}, 周期: {sample_data.get('interval')}")
        print(f"数据源: {sample_data.get('datasource')}")
        print(f"记录数: {sample_data.get('count')}")
        print("\n数据字段:")
        print("  - timestamp: 时间戳")
        print("  - symbol: 代码")
        print("  - open: 开盘价")
        print("  - high: 最高价")
        print("  - low: 最低价")
        print("  - close: 收盘价")
        print("  - volume: 成交量")
        
        print("\n前5条数据:")
        for i, item in enumerate(sample_data.get('data', [])[:5]):
            print(f"\n  第{i+1}条:")
            print(f"    时间: {item.get('timestamp')}")
            print(f"    代码: {item.get('symbol')}")
            print(f"    开: {item.get('open')}")
            print(f"    高: {item.get('high')}")
            print(f"    低: {item.get('low')}")
            print(f"    收: {item.get('close')}")
            print(f"    量: {item.get('volume')}")
    
    return {
        'total_records': total_records,
        'symbols': list(symbol_stats.keys()),
        'intervals': list(all_intervals),
        'valid_files': valid_files,
        'summary': summary
    }

if __name__ == "__main__":
    validate_downloaded_data()
