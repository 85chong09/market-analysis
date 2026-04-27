import sys
import json
import subprocess
import os
from datetime import datetime, timedelta

PROJECT_DIR = os.path.dirname(os.path.abspath(__file__))
DOWNLOADER_SCRIPT = os.path.join(PROJECT_DIR, "data_downloader.py")

SYMBOLS = [
    ("511380", "国债ETF", "sh"),
    ("300059", "东方财富", "sz"),
]

INTERVALS = [
    "1min",
    "5min",
    "15min",
    "30min",
    "1h",
    "1d",
]

DATASOURCE_PRIORITY = [
    "baostock",
    "akshare",
    "ashare",
]

def run_download(datasource, symbol, interval, start_date, end_date):
    args = [
        sys.executable,
        DOWNLOADER_SCRIPT,
        "download",
        datasource,
        symbol,
        interval,
        start_date if start_date else "",
        end_date if end_date else "",
        "10000",
    ]
    
    print(f"  执行: {' '.join(args[:6])}...")
    
    result = subprocess.run(
        args,
        capture_output=True,
        text=True,
        encoding='utf-8',
        errors='ignore'
    )
    
    stdout = result.stdout
    stderr = result.stderr
    
    if result.returncode != 0:
        return {
            "success": False,
            "message": f"进程返回非零代码: {result.returncode}",
            "stdout": stdout,
            "stderr": stderr
        }
    
    try:
        output = stdout.strip()
        if not output:
            return {
                "success": False,
                "message": "无输出",
                "stdout": stdout,
                "stderr": stderr
            }
        
        last_line = output.split('\n')[-1] if '\n' in output else output
        
        if last_line.strip().startswith('{'):
            data = json.loads(last_line)
            return {
                "success": data.get("success", False),
                "message": data.get("message", ""),
                "count": data.get("count", 0),
                "data": data,
                "stdout": stdout,
                "stderr": stderr
            }
        else:
            return {
                "success": False,
                "message": "输出不是JSON",
                "stdout": stdout,
                "stderr": stderr
            }
            
    except json.JSONDecodeError as e:
        return {
            "success": False,
            "message": f"JSON解析失败: {e}",
            "stdout": stdout,
            "stderr": stderr
        }

def download_with_fallback(symbol, interval, start_date, end_date):
    for datasource in DATASOURCE_PRIORITY:
        result = run_download(datasource, symbol, interval, start_date, end_date)
        
        if result.get("success"):
            result["datasource_used"] = datasource
            return result
        
        error_msg = result.get("message", "")
        
        if "未获取到" in error_msg or "无数据" in error_msg:
            print(f"    {datasource} 无数据，尝试下一个数据源...")
            continue
        
        if "请求数据类型不正确" in error_msg:
            print(f"    {datasource} 不支持 {interval}，尝试下一个数据源...")
            continue
        
        if "Connection" in error_msg or "RemoteDisconnected" in error_msg:
            print(f"    {datasource} 连接失败，尝试下一个数据源...")
            continue
        
        print(f"    {datasource} 失败: {error_msg}")
    
    return {
        "success": False,
        "message": f"所有数据源都无法获取 {symbol} 的 {interval} 数据",
        "datasource_used": None
    }

def main():
    print("=" * 70)
    print("批量下载 K线数据")
    print(f"项目目录: {PROJECT_DIR}")
    print(f"执行时间: {datetime.now().strftime('%Y-%m-%d %H:%M:%S')}")
    print("=" * 70)
    
    end_date = datetime.now().strftime('%Y-%m-%d')
    
    start_dates = {
        '1min': (datetime.now() - timedelta(days=5)).strftime('%Y-%m-%d'),
        '5min': (datetime.now() - timedelta(days=15)).strftime('%Y-%m-%d'),
        '15min': (datetime.now() - timedelta(days=30)).strftime('%Y-%m-%d'),
        '30min': (datetime.now() - timedelta(days=30)).strftime('%Y-%m-%d'),
        '1h': (datetime.now() - timedelta(days=60)).strftime('%Y-%m-%d'),
        '1d': (datetime.now() - timedelta(days=730)).strftime('%Y-%m-%d'),
    }
    
    results = []
    
    for symbol, name, market in SYMBOLS:
        print(f"\n{'='*70}")
        print(f"下载 {name} ({symbol})")
        print(f"{'='*70}")
        
        for interval in INTERVALS:
            start_date = start_dates.get(interval, (datetime.now() - timedelta(days=30)).strftime('%Y-%m-%d'))
            
            print(f"\n  [下载] {interval} (时间范围: {start_date} ~ {end_date})")
            
            result = download_with_fallback(symbol, interval, start_date, end_date)
            
            result_info = {
                "symbol": symbol,
                "name": name,
                "interval": interval,
                "success": result.get("success", False),
                "count": result.get("count", 0),
                "datasource": result.get("datasource_used"),
                "message": result.get("message", ""),
            }
            results.append(result_info)
            
            if result.get("success"):
                count = result.get("count", 0)
                ds = result.get("datasource_used", "unknown")
                print(f"  [成功] 获取到 {count} 条数据 (数据源: {ds})")
            else:
                msg = result.get("message", "未知错误")
                print(f"  [失败] {msg}")
    
    print("\n" + "=" * 70)
    print("下载结果汇总")
    print("=" * 70)
    
    for symbol, name, market in SYMBOLS:
        print(f"\n{name} ({symbol}):")
        symbol_results = [r for r in results if r["symbol"] == symbol]
        
        for r in symbol_results:
            status = "✓" if r["success"] else "✗"
            ds = r["datasource"] or "N/A"
            count = r["count"] if r["success"] else "-"
            print(f"  {status} {r['interval']:8}: {count:>6} 条 (数据源: {ds})")
    
    total_success = sum(1 for r in results if r["success"])
    total_total = len(results)
    print(f"\n总计: {total_success}/{total_total} 成功")
    
    success_count = {}
    fail_count = {}
    for r in results:
        if r["success"]:
            key = f"{r['symbol']}_{r['interval']}"
            success_count[key] = r["count"]
        else:
            key = f"{r['symbol']}_{r['interval']}"
            fail_count[key] = r["message"]
    
    print("\n详细数据:")
    print(json.dumps({"success": success_count, "failed": fail_count}, ensure_ascii=False, indent=2))
    
    return results

if __name__ == '__main__':
    main()
