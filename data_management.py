import os
import sys
import json
import subprocess
from pathlib import Path
from datetime import datetime
from collections import defaultdict

PROJECT_DIR = Path(r"d:\market-analysis")
DOWNLOADED_DATA_DIR = PROJECT_DIR / "downloaded_data"
DATA_DOWNLOADER = PROJECT_DIR / "data_downloader.py"

SYMBOLS = [
    ("511380", "国债ETF", "Fund"),
    ("300059", "东方财富", "Stock"),
]

INTERVALS = [
    ("1min", "1分钟", 60),
    ("5min", "5分钟", 300),
    ("15min", "15分钟", 900),
    ("30min", "30分钟", 1800),
    ("1h", "1小时", 3600),
    ("1d", "日线", 86400),
]

DATASOURCES = [
    ("baostock", "证券宝", "需要登录，支持历史数据"),
    ("akshare", "开源财经数据接口", "功能全面，网络不稳定"),
    ("ashare", "新浪数据源", "直接HTTP请求，实时行情"),
]

def check_dependencies():
    """检查Python依赖"""
    print("=" * 80)
    print("检查Python依赖")
    print("=" * 80)
    
    dependencies = [
        ("baostock", "baostock"),
        ("akshare", "akshare"),
    ]
    
    all_ok = True
    for module, package in dependencies:
        try:
            __import__(module)
            print(f"  ✓ {package} 已安装")
        except ImportError:
            print(f"  ✗ {package} 未安装 (pip install {package})")
            all_ok = False
    
    return all_ok

def test_datasource_connection(datasource, name, desc):
    """测试数据源连接"""
    print(f"\n测试 {name} ({datasource}) 连接...")
    print(f"  描述: {desc}")
    
    try:
        result = subprocess.run(
            [sys.executable, str(DATA_DOWNLOADER), "test", datasource],
            capture_output=True,
            text=True,
            encoding='utf-8',
            errors='ignore',
            timeout=60
        )
        
        stdout = result.stdout.strip()
        stderr = result.stderr.strip()
        
        if result.returncode == 0 and "SUCCESS" in stdout:
            print(f"  ✓ 连接成功")
            return True, "连接成功"
        else:
            error_msg = stderr if stderr else stdout
            print(f"  ✗ 连接失败: {error_msg[:200]}")
            return False, error_msg
    except subprocess.TimeoutExpired:
        print(f"  ✗ 连接超时")
        return False, "连接超时"
    except Exception as e:
        print(f"  ✗ 执行错误: {e}")
        return False, str(e)

def download_single(symbol, name, interval, interval_name):
    """下载单个标的的单个周期数据"""
    print(f"\n  下载 {name} ({symbol}) - {interval_name} ({interval})...")
    
    try:
        result = subprocess.run(
            [sys.executable, str(DATA_DOWNLOADER), "download", "ashare", symbol, interval, "", "", "500"],
            capture_output=True,
            text=True,
            encoding='utf-8',
            errors='ignore',
            timeout=120
        )
        
        stdout = result.stdout.strip()
        stderr = result.stderr.strip()
        
        if result.returncode != 0:
            return {
                "success": False,
                "message": f"进程错误: {stderr[:200] if stderr else stdout[:200]}"
            }
        
        try:
            lines = stdout.split('\n')
            for line in reversed(lines):
                line = line.strip()
                if line.startswith('{'):
                    data = json.loads(line)
                    success = data.get("success", False)
                    count = data.get("count", 0)
                    message = data.get("message", "")
                    
                    if success:
                        return {
                            "success": True,
                            "count": count,
                            "message": f"成功获取 {count} 条数据",
                            "data": data
                        }
                    else:
                        return {
                            "success": False,
                            "message": message
                        }
            
            return {
                "success": False,
                "message": f"无法解析输出: {stdout[:300]}"
            }
            
        except json.JSONDecodeError as e:
            return {
                "success": False,
                "message": f"JSON解析失败: {e}, 输出: {stdout[:200]}"
            }
            
    except subprocess.TimeoutExpired:
        return {
            "success": False,
            "message": "下载超时"
        }
    except Exception as e:
        return {
            "success": False,
            "message": f"执行错误: {e}"
        }

def batch_download():
    """批量下载所有标的和周期"""
    print("\n" + "=" * 80)
    print("批量数据下载")
    print("=" * 80)
    
    results = defaultdict(dict)
    total_success = 0
    total_failed = 0
    
    for symbol, name, stype in SYMBOLS:
        print(f"\n{'='*80}")
        print(f"标的: {name} ({symbol}) - {stype}")
        print(f"{'='*80}")
        
        for interval, interval_name, _ in INTERVALS:
            result = download_single(symbol, name, interval, interval_name)
            results[symbol][interval] = result
            
            if result["success"]:
                count = result.get("count", 0)
                print(f"    ✓ {interval_name}: {count} 条数据")
                total_success += 1
            else:
                msg = result.get("message", "未知错误")
                print(f"    ✗ {interval_name}: {msg[:50]}")
                total_failed += 1
    
    return results, total_success, total_failed

def generate_summary_report(ds_results, download_results, total_success, total_failed):
    """生成总结报告"""
    print("\n" + "=" * 80)
    print("总结报告")
    print("=" * 80)
    
    print("\n【数据源连接测试结果】")
    print("-" * 40)
    for ds, name, desc in DATASOURCES:
        success, msg = ds_results.get(ds, (False, "未测试"))
        status = "✓ 可用" if success else "✗ 不可用"
        print(f"  {name} ({ds}): {status}")
        if not success:
            print(f"    原因: {msg[:100]}")
    
    print("\n【数据下载结果】")
    print("-" * 40)
    print(f"  总成功: {total_success}")
    print(f"  总失败: {total_failed}")
    print(f"  成功率: {(total_success/(total_success+total_failed)*100) if (total_success+total_failed) > 0 else 0:.1f}%")
    
    for symbol, name, stype in SYMBOLS:
        print(f"\n  {name} ({symbol}):")
        symbol_res = download_results.get(symbol, {})
        
        for interval, interval_name, _ in INTERVALS:
            result = symbol_res.get(interval, {"success": False, "message": "未执行"})
            if result["success"]:
                count = result.get("count", 0)
                print(f"    ✓ {interval}: {count} 条")
            else:
                msg = result.get("message", "未知错误")
                print(f"    ✗ {interval}: {msg[:40]}")
    
    print("\n【已下载的数据文件】")
    print("-" * 40)
    if DOWNLOADED_DATA_DIR.exists():
        json_files = list(DOWNLOADED_DATA_DIR.glob("*_*.json"))
        json_files = [f for f in json_files if f.name != "download_summary.json"]
        
        if json_files:
            total_records = 0
            for f in sorted(json_files):
                try:
                    with open(f, 'r', encoding='utf-8') as fp:
                        data = json.load(fp)
                        count = data.get("count", 0)
                        symbol = data.get("symbol", "unknown")
                        interval = data.get("interval", "unknown")
                        total_records += count
                        print(f"    {f.name}: {symbol} {interval} - {count} 条")
                except Exception as e:
                    print(f"    {f.name}: 读取错误 - {e}")
            
            print(f"\n  总计: {len(json_files)} 个文件, {total_records} 条记录")
        else:
            print("  没有找到下载的数据文件")
    else:
        print(f"  下载目录不存在: {DOWNLOADED_DATA_DIR}")
    
    print("\n" + "=" * 80)
    print("技术实现说明")
    print("=" * 80)
    
    print("""
【项目架构】
  - 前端: React + TypeScript + Vite
  - 后端: Tauri 2.0 + Rust
  - 数据存储: Apache Arrow IPC (列式存储)
  - 数据源回退: baostock → akshare → ashare

【已实现的功能】
  1. 数据源回退策略 (commands.rs:1590-1952)
     - 优先级: baostock > akshare > ashare
     - 自动检测失败类型，决定是否切换数据源
     - 支持批量下载和存储

  2. Tauri命令
     - download_klines: 下载K线数据
     - download_and_store_klines: 下载并存储到Arrow数据库
     - download_klines_with_fallback: 带回退的下载
     - download_and_store_klines_with_fallback: 带回退的下载并存储
     - batch_download_and_store: 批量下载和存储
     - get_stored_symbols: 查询已存储的标的

  3. 数据存储格式 (Arrow)
     - 按月分区: market_data/symbol/year/month/data.arrow
     - 支持懒加载和内存映射
     - 列式存储，高效查询

【待完成的功能】
  1. 将已下载的JSON数据导入到Arrow数据库
  2. 验证数据存储成功
  3. 实现前端数据查询功能
""")

def main():
    """主函数"""
    print("=" * 80)
    print("市场分析系统 - 数据管理脚本")
    print(f"执行时间: {datetime.now().strftime('%Y-%m-%d %H:%M:%S')}")
    print("=" * 80)
    
    print("\n【步骤 1】检查依赖")
    check_dependencies()
    
    print("\n【步骤 2】测试数据源连接")
    ds_results = {}
    for ds, name, desc in DATASOURCES:
        success, msg = test_datasource_connection(ds, name, desc)
        ds_results[ds] = (success, msg)
    
    print("\n【步骤 3】批量下载数据")
    download_results, total_success, total_failed = batch_download()
    
    print("\n【步骤 4】生成报告")
    generate_summary_report(ds_results, download_results, total_success, total_failed)
    
    print("\n" + "=" * 80)
    print("执行完成")
    print("=" * 80)

if __name__ == "__main__":
    main()
