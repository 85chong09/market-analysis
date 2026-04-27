import sys
import os
import json
import subprocess
from datetime import datetime, timedelta
from typing import Dict, List, Any, Optional

PROJECT_DIR = os.path.dirname(os.path.abspath(__file__))
DOWNLOADER_PATH = os.path.join(PROJECT_DIR, "data_downloader.py")

SYMBOLS = [
    {"code": "511380", "name": "国债ETF", "type": "Fund"},
    {"code": "300059", "name": "东方财富", "type": "Stock"},
]

INTERVALS = [
    ("1min", "1分钟"),
    ("5min", "5分钟"),
    ("15min", "15分钟"),
    ("30min", "30分钟"),
    ("1h", "1小时"),
    ("1d", "日线"),
]

DATASOURCES = ["baostock", "akshare", "ashare"]

def run_downloader(
    datasource: str,
    symbol: str,
    interval: str,
    start_date: Optional[str] = None,
    end_date: Optional[str] = None,
) -> Dict[str, Any]:
    args = [
        sys.executable,
        DOWNLOADER_PATH,
        "download",
        datasource,
        symbol,
        interval,
    ]
    
    if start_date:
        args.append(start_date)
    else:
        args.append("")
    
    if end_date:
        args.append(end_date)
    else:
        args.append("")
    
    try:
        result = subprocess.run(
            args,
            capture_output=True,
            text=True,
            timeout=120,
            cwd=PROJECT_DIR,
        )
        
        stdout = result.stdout.strip()
        stderr = result.stderr.strip()
        
        if result.returncode != 0:
            return {
                "success": False,
                "message": f"执行失败: {stderr or stdout}",
                "raw_output": stdout,
            }
        
        if not stdout:
            return {
                "success": False,
                "message": "无输出",
                "raw_output": "",
            }
        
        try:
            return json.loads(stdout)
        except json.JSONDecodeError:
            return {
                "success": False,
                "message": f"JSON解析失败: {stdout[:200]}",
                "raw_output": stdout,
            }
            
    except subprocess.TimeoutExpired:
        return {
            "success": False,
            "message": "执行超时",
            "raw_output": "",
        }
    except Exception as e:
        return {
            "success": False,
            "message": f"执行异常: {str(e)}",
            "raw_output": "",
        }

def test_datasource_availability():
    print("=" * 70)
    print("测试数据源可用性")
    print("=" * 70)
    
    available = []
    for ds in DATASOURCES:
        print(f"\n测试 {ds}...")
        result = subprocess.run(
            [sys.executable, DOWNLOADER_PATH, "test", ds],
            capture_output=True,
            text=True,
            timeout=30,
            cwd=PROJECT_DIR,
        )
        
        try:
            data = json.loads(result.stdout.strip())
            if data.get("success"):
                print(f"  ✓ {ds} 可用: {data.get('message')}")
                available.append(ds)
            else:
                print(f"  ✗ {ds} 不可用: {data.get('message')}")
        except:
            print(f"  ✗ {ds} 测试失败")
    
    return available

def download_with_fallback(
    symbol: str,
    symbol_name: str,
    interval: str,
    interval_name: str,
    datasources: List[str],
) -> Dict[str, Any]:
    for ds in datasources:
        print(f"    尝试使用 {ds}...")
        result = run_downloader(ds, symbol, interval)
        
        if result.get("success"):
            count = result.get("count", 0)
            print(f"    ✓ 成功下载 {count} 条 {interval_name} 数据")
            return {
                "success": True,
                "datasource": ds,
                "count": count,
                "symbol": result.get("symbol"),
                "interval": result.get("interval"),
                "data": result.get("data", []),
                "message": result.get("message"),
            }
        else:
            msg = result.get("message", "未知错误")
            if "请求数据类型不正确" in msg or "未获取到" in msg:
                print(f"    - {ds} 不支持此周期: {msg}")
            else:
                print(f"    - {ds} 下载失败: {msg}")
    
    return {
        "success": False,
        "message": "所有数据源都无法下载此周期数据",
    }

def save_data_to_file(
    symbol: str,
    symbol_name: str,
    interval: str,
    data: List[Dict],
    datasource: str,
):
    if not data:
        return
    
    data_dir = os.path.join(PROJECT_DIR, "downloaded_data")
    os.makedirs(data_dir, exist_ok=True)
    
    filename = f"{symbol}_{interval}_{datetime.now().strftime('%Y%m%d_%H%M%S')}.json"
    filepath = os.path.join(data_dir, filename)
    
    output = {
        "symbol": symbol,
        "symbol_name": symbol_name,
        "interval": interval,
        "datasource": datasource,
        "download_time": datetime.now().isoformat(),
        "count": len(data),
        "data": data,
    }
    
    with open(filepath, "w", encoding="utf-8") as f:
        json.dump(output, f, ensure_ascii=False, indent=2)
    
    print(f"    数据已保存到: {filepath}")

def main():
    print("=" * 70)
    print("批量数据下载工具")
    print(f"下载时间: {datetime.now().strftime('%Y-%m-%d %H:%M:%S')}")
    print("=" * 70)
    
    available_datasources = test_datasource_availability()
    
    if not available_datasources:
        print("\n❌ 没有可用的数据源，无法下载数据")
        return
    
    print(f"\n可用数据源: {', '.join(available_datasources)}")
    
    results = []
    
    for symbol_info in SYMBOLS:
        symbol = symbol_info["code"]
        symbol_name = symbol_info["name"]
        symbol_type = symbol_info["type"]
        
        print("\n" + "=" * 70)
        print(f"下载 {symbol_name} ({symbol}) - {symbol_type}")
        print("=" * 70)
        
        symbol_results = {
            "symbol": symbol,
            "name": symbol_name,
            "type": symbol_type,
            "intervals": {},
        }
        
        for interval, interval_name in INTERVALS:
            print(f"\n  下载 {interval_name} 数据...")
            
            result = download_with_fallback(
                symbol,
                symbol_name,
                interval,
                interval_name,
                available_datasources,
            )
            
            symbol_results["intervals"][interval] = result
            
            if result["success"]:
                save_data_to_file(
                    symbol,
                    symbol_name,
                    interval,
                    result.get("data", []),
                    result.get("datasource", "unknown"),
                )
        
        results.append(symbol_results)
    
    print("\n" + "=" * 70)
    print("下载结果汇总")
    print("=" * 70)
    
    total_success = 0
    total_failed = 0
    
    for r in results:
        print(f"\n{r['name']} ({r['symbol']}):")
        for interval, interval_name in INTERVALS:
            result = r["intervals"].get(interval, {})
            if result.get("success"):
                print(f"  ✓ {interval_name}: {result.get('count')} 条数据 (数据源: {result.get('datasource')})")
                total_success += 1
            else:
                print(f"  ✗ {interval_name}: {result.get('message', '失败')}")
                total_failed += 1
    
    print(f"\n总计: 成功 {total_success} 个周期, 失败 {total_failed} 个周期")
    
    summary_path = os.path.join(PROJECT_DIR, "downloaded_data", "download_summary.json")
    with open(summary_path, "w", encoding="utf-8") as f:
        json.dump({
            "download_time": datetime.now().isoformat(),
            "total_success": total_success,
            "total_failed": total_failed,
            "results": results,
        }, f, ensure_ascii=False, indent=2)
    print(f"\n下载摘要已保存到: {summary_path}")

if __name__ == "__main__":
    main()
