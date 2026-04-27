import sys
import os
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from data_downloader import DataDownloader

print("=" * 60)
print("测试 Ashare 各周期支持情况")
print("=" * 60)

downloader = DataDownloader('ashare')

# 测试用例 - 东方财富
symbol = '300059'
intervals = ['1min', '5min', '15min', '30min', '1h', '1d']

print(f"\n测试标的: {symbol} (东方财富)")
print("-" * 60)

for interval in intervals:
    print(f"\n--- {interval} ---")
    result = downloader.download_klines(symbol, interval, count=5)
    if result.get('success'):
        print(f"  ✓ 成功: {result.get('count')} 条数据")
        if result.get('data') and len(result['data']) > 0:
            print(f"    最新: {result['data'][0]['timestamp']} - 收盘: {result['data'][0]['close']}")
    else:
        print(f"  ✗ 失败: {result.get('message')[:100]}")

# 测试国债ETF
symbol = '511380'
print(f"\n\n测试标的: {symbol} (国债ETF)")
print("-" * 60)

for interval in intervals:
    print(f"\n--- {interval} ---")
    result = downloader.download_klines(symbol, interval, count=5)
    if result.get('success'):
        print(f"  ✓ 成功: {result.get('count')} 条数据")
        if result.get('data') and len(result['data']) > 0:
            print(f"    最新: {result['data'][0]['timestamp']} - 收盘: {result['data'][0]['close']}")
    else:
        print(f"  ✗ 失败: {result.get('message')[:100]}")

# 测试贵州茅台
symbol = '600519'
print(f"\n\n测试标的: {symbol} (贵州茅台)")
print("-" * 60)

for interval in intervals:
    print(f"\n--- {interval} ---")
    result = downloader.download_klines(symbol, interval, count=5)
    if result.get('success'):
        print(f"  ✓ 成功: {result.get('count')} 条数据")
        if result.get('data') and len(result['data']) > 0:
            print(f"    最新: {result['data'][0]['timestamp']} - 收盘: {result['data'][0]['close']}")
    else:
        print(f"  ✗ 失败: {result.get('message')[:100]}")
